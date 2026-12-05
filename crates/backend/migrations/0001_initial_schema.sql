-- ICEPEAR PostgreSQL Schema (Single-User Personal IELTS Academic App)
-- Source of truth: docs/DB_SCHEMA.md

CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    email VARCHAR(255) UNIQUE NOT NULL,
    password_hash TEXT NOT NULL,
    target_band NUMERIC(2,1) NOT NULL DEFAULT 7.5
        CHECK (target_band >= 0.0 AND target_band <= 9.0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS attempts (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    test_key VARCHAR(32) NOT NULL,
    domain VARCHAR(16) NOT NULL
        CHECK (domain IN ('LISTENING', 'READING')),
    status VARCHAR(16) NOT NULL DEFAULT 'in_progress'
        CHECK (status IN ('in_progress', 'completed')),
    correct_count SMALLINT,
    total_questions SMALLINT NOT NULL DEFAULT 40,
    band_score NUMERIC(2,1)
        CHECK (band_score IS NULL OR (band_score >= 0.0 AND band_score <= 9.0)),
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    submitted_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_attempts_user_test
    ON attempts (user_id, test_key, started_at DESC);

CREATE TABLE IF NOT EXISTS attempt_answers (
    id UUID PRIMARY KEY,
    attempt_id UUID NOT NULL REFERENCES attempts(id) ON DELETE CASCADE,
    question_number SMALLINT NOT NULL,
    user_response JSONB NOT NULL,
    is_correct BOOLEAN NOT NULL,
    CONSTRAINT uq_attempt_question UNIQUE (attempt_id, question_number)
);

CREATE TABLE IF NOT EXISTS writing_submissions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    test_key VARCHAR(32) NOT NULL,
    section_code VARCHAR(32) NOT NULL,
    task_number SMALLINT NOT NULL
        CHECK (task_number IN (1, 2)),
    essay_text TEXT NOT NULL,
    word_count INTEGER NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'processing', 'completed', 'failed')),
    score_task NUMERIC(2,1),
    score_coherence NUMERIC(2,1),
    score_lexical NUMERIC(2,1),
    score_grammar NUMERIC(2,1),
    overall_band NUMERIC(2,1),
    feedback_json JSONB,
    error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    scored_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_writing_user_created
    ON writing_submissions (user_id, created_at DESC);
