import fs from 'node:fs';
import path from 'node:path';
import {
  ingestQuestionBankCsv,
  loadPatchesFromDisk,
} from '../src/services/csv-ingestion.service';

const ROOT_DIR = process.cwd();
const RAW_CSV_NAME =
  'Studzie Question Banks - IELTS Cambridge_ Academic - Studzie Question Banks - IELTS Cambridge_ Academic.csv';

const candidateCsvPaths = [
  path.join(ROOT_DIR, 'data/raw', RAW_CSV_NAME),
  path.join(ROOT_DIR, RAW_CSV_NAME),
];

const csvPath = candidateCsvPaths.find((candidate) => fs.existsSync(candidate));
if (!csvPath) {
  throw new Error(`Raw CSV file not found in ${candidateCsvPaths.join(' or ')}`);
}

const csvContent = fs.readFileSync(csvPath, 'utf-8');
const { patches, writingFixes } = loadPatchesFromDisk(ROOT_DIR);
const dataset = ingestQuestionBankCsv({ csvContent, patches, writingFixes });

for (const suite of dataset.suites) {
  if (suite.domain !== 'WRITING' && suite.totalQuestions !== 40) {
    throw new Error(
      `Suite ${suite.testKey} has ${suite.totalQuestions} questions (expected 40)`
    );
  }
}

const outPath = path.join(ROOT_DIR, 'data/generated/question-bank.normalized.json');
fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, JSON.stringify(dataset, null, 2), 'utf-8');

process.stdout.write(
  `Generated ${outPath}: ${dataset.totalRowsProcessed} rows -> ${dataset.suites.length} suites.\n`
);
