use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::write::ZlibEncoder;
use flate2::Compression;
use image::GenericImageView;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Standard A4 portrait dimensions in PDF points (`210mm x 297mm`).
const PAGE_WIDTH: f32 = 595.28;
const PAGE_HEIGHT: f32 = 841.89;
const MARGIN_X: f32 = 48.0;
const MARGIN_TOP: f32 = 48.0;
const MARGIN_BOTTOM: f32 = 58.0;
const CONTENT_WIDTH: f32 = PAGE_WIDTH - (MARGIN_X * 2.0);

/// Official ICEPEAR GSM palette converted to normalized PDF RGB `[0.0..=1.0]`.
const OXFORD_NAVY: (f32, f32, f32) = (30.0 / 255.0, 58.0 / 255.0, 138.0 / 255.0);
const GLACIER_BLUE: (f32, f32, f32) = (56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0);
const ICE_TINT: (f32, f32, f32) = (224.0 / 255.0, 242.0 / 255.0, 254.0 / 255.0);
const AMBER_GOLD: (f32, f32, f32) = (245.0 / 255.0, 158.0 / 255.0, 11.0 / 255.0);
const SLATE_CHARCOAL: (f32, f32, f32) = (51.0 / 255.0, 65.0 / 255.0, 85.0 / 255.0);
const SLATE_MUTED: (f32, f32, f32) = (100.0 / 255.0, 116.0 / 255.0, 139.0 / 255.0);
const BORDER_SUBTLE: (f32, f32, f32) = (203.0 / 255.0, 213.0 / 255.0, 225.0 / 255.0);
const WHITE: (f32, f32, f32) = (1.0, 1.0, 1.0);

/// Errors returned while generating or saving an IELTS Writing PDF export.
#[derive(Debug, Error)]
pub enum PdfExportError {
    #[error("essay text must not be empty")]
    EmptyEssay,
    #[error("failed to decode embedded image: {0}")]
    InvalidImage(String),
    #[error("failed to compress image stream: {0}")]
    Compression(String),
    #[error("failed to write PDF file: {0}")]
    Io(#[from] std::io::Error),
}

/// Optional visual stimulus image (PNG, JPEG, or WebP) embedded into the exported PDF.
#[derive(Debug, Clone)]
pub struct WritingPdfImage {
    pub bytes: Vec<u8>,
    pub caption: Option<String>,
}

/// Complete input payload for generating a mentor/AI-ready IELTS Writing PDF document.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WritingPdfDocument {
    pub test_key: String,
    pub section_code: String,
    pub task_number: u8,
    pub exported_at: String,
    pub target_band: Option<f32>,
    pub prompt_text: String,
    pub passage_text: Option<String>,
    pub essay_text: String,
    #[serde(skip)]
    pub image: Option<WritingPdfImage>,
}

/// Returns the IELTS Academic recommended minimum word count (`150` Task 1, `250` Task 2).
pub const fn recommended_min_words(task_number: u8) -> usize {
    if task_number == 1 {
        150
    } else {
        250
    }
}

/// Sanitizes UTF-8 text into clean PDF WinAnsi / ASCII-safe bytes so smart quotes,
/// dashes, and non-breaking spaces never render as mojibake in PDF viewers or AI parsers.
pub fn sanitize_pdf_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\u{2018}' | '\u{2019}' | '\u{2032}' => out.push('\''),
            '\u{201C}' | '\u{201D}' | '\u{2033}' => out.push('"'),
            '\u{2013}' | '\u{2014}' | '\u{2212}' => out.push('-'),
            '\u{2026}' => out.push_str("..."),
            '\u{00A0}' | '\t' => out.push(' '),
            '\u{2022}' => out.push_str("- "),
            '\r' => {}
            c if (' '..='~').contains(&c) || c == '\n' => out.push(c),
            '£' => out.push_str("GBP "),
            '€' => out.push_str("EUR "),
            '°' => out.push_str(" deg"),
            _ => out.push(' '),
        }
    }
    out
}

/// Word-wraps `text` cleanly into lines that fit within `max_width_pt` at `font_size`.
pub fn wrap_text_lines(text: &str, font_size: f32, max_width_pt: f32) -> Vec<String> {
    let sanitized = sanitize_pdf_text(text);
    let mut lines = Vec::new();
    let avg_char_width = font_size * 0.50;
    let max_chars = ((max_width_pt / avg_char_width).floor() as usize).max(16);

    for raw_para in sanitized.split('\n') {
        let trimmed = raw_para.trim();
        if trimmed.is_empty() {
            lines.push(String::new());
            continue;
        }

        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            if current.is_empty() {
                if word.len() <= max_chars {
                    current.push_str(word);
                } else {
                    for chunk in split_long_word(word, max_chars) {
                        lines.push(chunk);
                    }
                }
            } else if current.len() + 1 + word.len() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                if word.len() <= max_chars {
                    current = word.to_string();
                } else {
                    let mut chunks = split_long_word(word, max_chars);
                    let last = chunks.pop().unwrap_or_default();
                    lines.extend(chunks);
                    current = last;
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }

    lines
}

fn split_long_word(word: &str, max_chars: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut start = 0;
    while start < word.len() {
        let end = (start + max_chars).min(word.len());
        parts.push(word[start..end].to_string());
        start = end;
    }
    parts
}

struct PreparedImage {
    width_px: u32,
    height_px: u32,
    zlib_rgb: Vec<u8>,
    caption: String,
}

fn decode_image_for_pdf(img: &WritingPdfImage) -> Result<PreparedImage, PdfExportError> {
    let decoded = image::load_from_memory(&img.bytes)
        .map_err(|err| PdfExportError::InvalidImage(err.to_string()))?;
    let (width_px, height_px) = decoded.dimensions();
    if width_px == 0 || height_px == 0 {
        return Err(PdfExportError::InvalidImage(
            "image has zero width or height".to_string(),
        ));
    }

    // Flatten RGBA onto pure white so transparent PNG charts never render with black boxes.
    let rgba = decoded.to_rgba8();
    let mut rgb = Vec::with_capacity((width_px * height_px * 3) as usize);
    for px in rgba.pixels() {
        let alpha = f32::from(px[3]) / 255.0;
        let inv = 1.0 - alpha;
        let r = (f32::from(px[0]) * alpha + 255.0 * inv).round() as u8;
        let g = (f32::from(px[1]) * alpha + 255.0 * inv).round() as u8;
        let b = (f32::from(px[2]) * alpha + 255.0 * inv).round() as u8;
        rgb.push(r);
        rgb.push(g);
        rgb.push(b);
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&rgb)
        .map_err(|err| PdfExportError::Compression(err.to_string()))?;
    let zlib_rgb = encoder
        .finish()
        .map_err(|err| PdfExportError::Compression(err.to_string()))?;

    let caption = img
        .caption
        .as_deref()
        .map(sanitize_pdf_text)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Task Visual Stimulus".to_string());

    Ok(PreparedImage {
        width_px,
        height_px,
        zlib_rgb,
        caption,
    })
}

struct PageBuilder {
    pages: Vec<Content>,
    current: Content,
    cursor_y: f32,
}

impl PageBuilder {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            current: Content::new(),
            cursor_y: PAGE_HEIGHT - MARGIN_TOP,
        }
    }

    fn ensure_space(&mut self, needed_pt: f32) {
        if self.cursor_y - needed_pt < MARGIN_BOTTOM {
            self.new_page();
        }
    }

    fn new_page(&mut self) {
        let finished = std::mem::replace(&mut self.current, Content::new());
        self.pages.push(finished);
        self.cursor_y = PAGE_HEIGHT - MARGIN_TOP;
    }

    fn draw_text(
        &mut self,
        font: Name<'_>,
        size: f32,
        x: f32,
        y: f32,
        color: (f32, f32, f32),
        text: &str,
    ) {
        self.current.set_fill_rgb(color.0, color.1, color.2);
        self.current.begin_text();
        self.current.set_font(font, size);
        self.current.next_line(x, y);
        self.current.show(Str(text.as_bytes()));
        self.current.end_text();
    }

    fn draw_section_heading(&mut self, title: &str) {
        self.ensure_space(34.0);
        self.cursor_y -= 6.0;
        let bar_y = self.cursor_y - 16.0;
        self.current
            .set_fill_rgb(ICE_TINT.0, ICE_TINT.1, ICE_TINT.2)
            .rect(MARGIN_X, bar_y, CONTENT_WIDTH, 20.0)
            .fill_nonzero();
        self.current
            .set_fill_rgb(GLACIER_BLUE.0, GLACIER_BLUE.1, GLACIER_BLUE.2)
            .rect(MARGIN_X, bar_y, 4.0, 20.0)
            .fill_nonzero();
        self.draw_text(
            Name(b"F2"),
            10.5,
            MARGIN_X + 10.0,
            bar_y + 6.0,
            OXFORD_NAVY,
            &sanitize_pdf_text(title),
        );
        self.cursor_y = bar_y - 12.0;
    }

    fn draw_wrapped_block(
        &mut self,
        text: &str,
        font: Name<'_>,
        font_size: f32,
        leading: f32,
        color: (f32, f32, f32),
    ) {
        let lines = wrap_text_lines(text, font_size, CONTENT_WIDTH);
        for line in lines {
            if line.is_empty() {
                self.cursor_y -= leading * 0.6;
                continue;
            }
            self.ensure_space(leading + 2.0);
            self.draw_text(font, font_size, MARGIN_X, self.cursor_y, color, &line);
            self.cursor_y -= leading;
        }
        self.cursor_y -= 6.0;
    }

    fn finish_pages(mut self) -> Vec<Content> {
        self.pages.push(self.current);
        let total_pages = self.pages.len();
        for (idx, page) in self.pages.iter_mut().enumerate() {
            let footer_y = 28.0;
            page.set_stroke_rgb(BORDER_SUBTLE.0, BORDER_SUBTLE.1, BORDER_SUBTLE.2)
                .set_line_width(0.75)
                .move_to(MARGIN_X, footer_y + 14.0)
                .line_to(PAGE_WIDTH - MARGIN_X, footer_y + 14.0)
                .stroke();

            page.set_fill_rgb(SLATE_MUTED.0, SLATE_MUTED.1, SLATE_MUTED.2);
            page.begin_text();
            page.set_font(Name(b"F1"), 8.5);
            page.next_line(MARGIN_X, footer_y);
            page.show(Str(
                b"ICEPEAR Personal IELTS Academic Export - Ready for AI or Mentor Review",
            ));
            page.end_text();

            let page_label = format!("Page {} of {}", idx + 1, total_pages);
            page.begin_text();
            page.set_font(Name(b"F2"), 8.5);
            page.next_line(PAGE_WIDTH - MARGIN_X - 58.0, footer_y);
            page.show(Str(page_label.as_bytes()));
            page.end_text();
        }
        self.pages
    }
}

/// Generates a valid, multi-page A4 PDF containing the IELTS Writing prompt, optional
/// passage, optional embedded stimulus image, candidate essay, and evaluation rubric box.
pub fn generate_writing_pdf_bytes(doc: &WritingPdfDocument) -> Result<Vec<u8>, PdfExportError> {
    let word_count = crate::count_words(&doc.essay_text);
    if word_count == 0 {
        return Err(PdfExportError::EmptyEssay);
    }

    let prepared_img = match &doc.image {
        Some(img) => Some(decode_image_for_pdf(img)?),
        None => None,
    };

    let min_words = recommended_min_words(doc.task_number);
    let mut builder = PageBuilder::new();

    // --- Top Oxford Navy Brand Banner ---
    let banner_h = 66.0;
    let banner_y = PAGE_HEIGHT - MARGIN_TOP - banner_h;
    builder
        .current
        .set_fill_rgb(OXFORD_NAVY.0, OXFORD_NAVY.1, OXFORD_NAVY.2)
        .rect(MARGIN_X, banner_y, CONTENT_WIDTH, banner_h)
        .fill_nonzero();
    builder
        .current
        .set_fill_rgb(GLACIER_BLUE.0, GLACIER_BLUE.1, GLACIER_BLUE.2)
        .rect(MARGIN_X, banner_y, CONTENT_WIDTH, 4.0)
        .fill_nonzero();

    builder.draw_text(
        Name(b"F2"),
        18.0,
        MARGIN_X + 16.0,
        banner_y + 40.0,
        WHITE,
        "ICEPEAR  |  IELTS Academic Writing",
    );

    let sub_header = format!(
        "Suite: {}   |   Section: {}   |   Task {}",
        sanitize_pdf_text(&doc.test_key),
        sanitize_pdf_text(&doc.section_code),
        doc.task_number
    );
    builder.draw_text(
        Name(b"F1"),
        10.0,
        MARGIN_X + 16.0,
        banner_y + 18.0,
        ICE_TINT,
        &sub_header,
    );

    // Amber Gold Word Count pill on right edge of banner
    let badge_w = 112.0;
    let badge_h = 22.0;
    let badge_x = PAGE_WIDTH - MARGIN_X - badge_w - 14.0;
    let badge_y = banner_y + 34.0;
    builder
        .current
        .set_fill_rgb(AMBER_GOLD.0, AMBER_GOLD.1, AMBER_GOLD.2)
        .rect(badge_x, badge_y, badge_w, badge_h)
        .fill_nonzero();
    let wc_label = format!("{word_count} / {min_words} words");
    builder.draw_text(
        Name(b"F2"),
        9.5,
        badge_x + 10.0,
        badge_y + 7.0,
        OXFORD_NAVY,
        &wc_label,
    );

    builder.cursor_y = banner_y - 16.0;

    // Metadata line (exported date + target band)
    let target_str = doc
        .target_band
        .map(|b| format!("Target Band: {b:.1}"))
        .unwrap_or_else(|| "Target Band: 8.0".to_string());
    let meta_line = format!(
        "Exported: {}    |    {}    |    Status: {}",
        sanitize_pdf_text(&doc.exported_at),
        target_str,
        if word_count >= min_words {
            "Minimum word count met"
        } else {
            "Below recommended word count"
        }
    );
    builder.draw_text(
        Name(b"F1"),
        9.0,
        MARGIN_X,
        builder.cursor_y,
        SLATE_MUTED,
        &meta_line,
    );
    builder.cursor_y -= 18.0;

    // --- Section 1: Task Prompt ---
    if !doc.prompt_text.trim().is_empty() {
        builder.draw_section_heading(&format!("1. TASK {} PROMPT", doc.task_number));
        builder.draw_wrapped_block(&doc.prompt_text, Name(b"F3"), 10.5, 15.0, SLATE_CHARCOAL);
    }

    // --- Optional Section: Passage Text ---
    if let Some(passage) = doc.passage_text.as_deref() {
        if !passage.trim().is_empty() {
            builder.draw_section_heading("REFERENCE PASSAGE");
            builder.draw_wrapped_block(passage, Name(b"F3"), 10.0, 14.5, SLATE_CHARCOAL);
        }
    }

    // --- Optional Section: Embedded Visual Stimulus Image ---
    if let Some(img) = &prepared_img {
        let max_img_w = CONTENT_WIDTH - 16.0;
        let max_img_h = 260.0;
        let scale_w = max_img_w / (img.width_px as f32);
        let scale_h = max_img_h / (img.height_px as f32);
        let scale = scale_w.min(scale_h).min(1.0);
        let draw_w = (img.width_px as f32) * scale;
        let draw_h = (img.height_px as f32) * scale;

        builder.ensure_space(draw_h + 62.0);
        builder.draw_section_heading("VISUAL STIMULUS");

        let box_x = MARGIN_X + (CONTENT_WIDTH - draw_w) / 2.0;
        let box_y = builder.cursor_y - draw_h;

        builder
            .current
            .set_stroke_rgb(BORDER_SUBTLE.0, BORDER_SUBTLE.1, BORDER_SUBTLE.2)
            .set_line_width(1.0)
            .rect(box_x - 4.0, box_y - 4.0, draw_w + 8.0, draw_h + 8.0)
            .stroke();

        builder
            .current
            .save_state()
            .transform([draw_w, 0.0, 0.0, draw_h, box_x, box_y])
            .x_object(Name(b"Im1"))
            .restore_state();

        builder.cursor_y = box_y - 16.0;
        builder.draw_text(
            Name(b"F1"),
            8.5,
            MARGIN_X,
            builder.cursor_y,
            SLATE_MUTED,
            &img.caption,
        );
        builder.cursor_y -= 16.0;
    }

    // --- Candidate Essay Section ---
    builder.draw_section_heading(&format!("CANDIDATE RESPONSE ({word_count} WORDS)"));
    builder.draw_wrapped_block(&doc.essay_text, Name(b"F1"), 11.0, 16.5, SLATE_CHARCOAL);

    // --- Mentor / AI Evaluation Rubric Sheet ---
    builder.ensure_space(92.0);
    builder.draw_section_heading("MENTOR / AI BAND EVALUATION RUBRIC (0.0 - 9.0)");
    let box_h = 54.0;
    let box_y = builder.cursor_y - box_h;
    builder
        .current
        .set_stroke_rgb(BORDER_SUBTLE.0, BORDER_SUBTLE.1, BORDER_SUBTLE.2)
        .set_line_width(1.0)
        .rect(MARGIN_X, box_y, CONTENT_WIDTH, box_h)
        .stroke();

    let ta_title = if doc.task_number == 1 {
        "Task Achievement"
    } else {
        "Task Response"
    };
    let cols = [ta_title, "Coherence", "Lexical", "Grammar", "Overall Band"];
    let col_w = CONTENT_WIDTH / (cols.len() as f32);
    for (idx, label) in cols.iter().enumerate() {
        let col_x = MARGIN_X + (idx as f32) * col_w;
        if idx > 0 {
            builder
                .current
                .set_stroke_rgb(BORDER_SUBTLE.0, BORDER_SUBTLE.1, BORDER_SUBTLE.2)
                .move_to(col_x, box_y)
                .line_to(col_x, box_y + box_h)
                .stroke();
        }
        builder.draw_text(
            Name(b"F2"),
            8.5,
            col_x + 8.0,
            box_y + 38.0,
            OXFORD_NAVY,
            label,
        );
        builder.draw_text(
            Name(b"F1"),
            9.5,
            col_x + 8.0,
            box_y + 14.0,
            SLATE_MUTED,
            "_____ / 9.0",
        );
    }

    // --- Assemble PDF 1.7 Binary ---
    let page_contents = builder.finish_pages();
    let mut pdf = Pdf::new();

    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let font_regular_id = Ref::new(3);
    let font_bold_id = Ref::new(4);
    let font_serif_id = Ref::new(5);
    let mut next_id = 6i32;

    let image_ref = if prepared_img.is_some() {
        let r = Ref::new(next_id);
        next_id += 1;
        Some(r)
    } else {
        None
    };

    let mut page_ids = Vec::with_capacity(page_contents.len());
    let mut content_ids = Vec::with_capacity(page_contents.len());
    for _ in 0..page_contents.len() {
        page_ids.push(Ref::new(next_id));
        next_id += 1;
        content_ids.push(Ref::new(next_id));
        next_id += 1;
    }

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);

    pdf.type1_font(font_regular_id)
        .base_font(Name(b"Helvetica"));
    pdf.type1_font(font_bold_id)
        .base_font(Name(b"Helvetica-Bold"));
    pdf.type1_font(font_serif_id)
        .base_font(Name(b"Times-Roman"));

    if let (Some(img_ref), Some(img)) = (image_ref, &prepared_img) {
        let mut xobj = pdf.image_xobject(img_ref, &img.zlib_rgb);
        xobj.filter(Filter::FlateDecode);
        xobj.width(img.width_px as i32);
        xobj.height(img.height_px as i32);
        xobj.color_space().device_rgb();
        xobj.bits_per_component(8);
        xobj.finish();
    }

    for (idx, content) in page_contents.into_iter().enumerate() {
        let page_id = page_ids[idx];
        let content_id = content_ids[idx];

        let mut page = pdf.page(page_id);
        page.parent(page_tree_id);
        page.media_box(Rect::new(0.0, 0.0, PAGE_WIDTH, PAGE_HEIGHT));
        page.contents(content_id);
        let mut resources = page.resources();
        resources
            .fonts()
            .pair(Name(b"F1"), font_regular_id)
            .pair(Name(b"F2"), font_bold_id)
            .pair(Name(b"F3"), font_serif_id);
        if let Some(img_ref) = image_ref {
            resources.x_objects().pair(Name(b"Im1"), img_ref);
        }
        resources.finish();
        page.finish();

        let stream_bytes = content.finish();
        pdf.stream(content_id, &stream_bytes);
    }

    Ok(pdf.finish())
}

/// Generates the PDF and writes it cleanly to `output_path` (creating parent directories if needed).
pub fn export_writing_pdf_to_file(
    doc: &WritingPdfDocument,
    output_path: impl AsRef<Path>,
) -> Result<usize, PdfExportError> {
    let pdf_bytes = generate_writing_pdf_bytes(doc)?;
    let path = output_path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, &pdf_bytes)?;
    Ok(pdf_bytes.len())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn sample_doc() -> WritingPdfDocument {
        WritingPdfDocument {
            test_key: "C19_T1_W".to_string(),
            section_code: "C19_T1_W_T1".to_string(),
            task_number: 1,
            exported_at: "2026-12-05 22:45 UTC".to_string(),
            target_band: Some(8.0),
            prompt_text: "The graph below gives information on participants at a Melbourne social centre (2000–2020).".to_string(),
            passage_text: Some("Reference note: Focus on key trends and comparisons — omit minor fluctuations.".to_string()),
            essay_text: "The line graph illustrates participation trends across five activities at a social centre in Melbourne between 2000 and 2020.\n\nOverall, film club remained the most popular activity throughout the period, while table tennis experienced the sharpest rise after 2010.".to_string(),
            image: None,
        }
    }

    #[test]
    fn generates_valid_pdf_with_prompt_passage_essay_and_rubric() {
        let doc = sample_doc();
        let bytes = generate_writing_pdf_bytes(&doc).expect("PDF generation should succeed");
        assert!(bytes.starts_with(b"%PDF-1.7"));
        assert!(bytes.windows(5).any(|w| w == b"%%EOF"));

        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("ICEPEAR"));
        assert!(text.contains("C19_T1_W_T1"));
        assert!(text.contains("REFERENCE PASSAGE"));
        assert!(text.contains("film club remained the most popular"));
        assert!(text.contains("MENTOR / AI BAND EVALUATION RUBRIC"));
    }

    #[test]
    fn embeds_real_png_and_jpeg_images_as_pdf_image_xobjects() {
        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let png_bytes = fs::read(repo_root.join("crates/mobile/assets/mascot/idle_welcome.png"))
            .expect("png asset should exist");
        let jpeg_bytes = fs::read(repo_root.join("icon/icon.jpeg")).expect("icon.jpeg should exist");

        for (label, raw_bytes) in [("PNG", png_bytes), ("JPEG", jpeg_bytes)] {
            let mut doc = sample_doc();
            doc.image = Some(WritingPdfImage {
                bytes: raw_bytes,
                caption: Some(format!("Stimulus chart ({label})")),
            });
            let pdf_bytes =
                generate_writing_pdf_bytes(&doc).expect("PDF with embedded image should build");
            let text = String::from_utf8_lossy(&pdf_bytes);
            assert!(
                text.contains("/Subtype /Image"),
                "{label} PDF must contain an embedded Image XObject"
            );
            assert!(
                text.contains("/Im1"),
                "{label} PDF must reference XObject /Im1"
            );
        }
    }

    #[test]
    fn paginates_long_essays_across_multiple_a4_pages() {
        let mut doc = sample_doc();
        doc.task_number = 2;
        let long_para = "Academic cooperation encourages shared problem-solving across schools, universities, and modern workplaces while fostering long-term trust among diverse teams. ";
        doc.essay_text = (0..18)
            .map(|i| format!("Paragraph {}: {}", i + 1, long_para.repeat(3)))
            .collect::<Vec<_>>()
            .join("\n\n");

        let pdf_bytes = generate_writing_pdf_bytes(&doc).expect("long essay PDF should build");
        let text = String::from_utf8_lossy(&pdf_bytes);
        assert!(text.contains("Page 1 of "));
        assert!(text.contains("Page 2 of "));
    }

    #[test]
    fn rejects_empty_essays_and_sanitizes_unicode_punctuation() {
        let mut empty = sample_doc();
        empty.essay_text = "   \n\t  ".to_string();
        assert!(matches!(
            generate_writing_pdf_bytes(&empty),
            Err(PdfExportError::EmptyEssay)
        ));

        let sanitized = sanitize_pdf_text("“Smart” — isn’t it… £50");
        assert_eq!(sanitized, "\"Smart\" - isn't it... GBP 50");
    }

    #[test]
    fn exports_pdf_to_disk_cleanly() {
        let doc = sample_doc();
        let out_path = std::env::temp_dir().join("icepear_f19_writing_export_test.pdf");
        let written = export_writing_pdf_to_file(&doc, &out_path).expect("file export");
        assert!(written > 1000);
        let disk_bytes = fs::read(&out_path).expect("read exported pdf");
        assert!(disk_bytes.starts_with(b"%PDF-1.7"));
        let _ = fs::remove_file(&out_path);
    }
}
