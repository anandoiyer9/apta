#!/usr/bin/env node

import { spawnSync } from "node:child_process";
import { mkdir, readFile, unlink, writeFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";

const apiKey = process.env.DEEPGRAM_API_KEY;
if (!apiKey) {
  throw new Error("DEEPGRAM_API_KEY must be set without committing it to the repository");
}

const sourcePath = path.resolve(process.argv[2] ?? "scripts/apta-product-proof-narration.txt");
const outputPath = path.resolve(
  process.argv[3]
    ?? "artifacts/videos/apta-product-proof-2026-08-28/narration-deepgram-jupiter.mp3",
);
const model = process.env.DEEPGRAM_VOICE_MODEL ?? "aura-2-jupiter-en";
const narration = (await readFile(sourcePath, "utf8")).trim();

function splitNarration(text, maximumCharacters = 1_800) {
  const chunks = [];
  let current = "";
  for (const paragraph of text.split(/\n\s*\n/)) {
    const candidate = current ? `${current}\n\n${paragraph}` : paragraph;
    if (candidate.length <= maximumCharacters) {
      current = candidate;
      continue;
    }
    if (current) chunks.push(current);
    current = paragraph;
  }
  if (current) chunks.push(current);
  return chunks;
}

await mkdir(path.dirname(outputPath), { recursive: true });
const audioParts = [];
for (const chunk of splitNarration(narration)) {
  const response = await fetch(
    `https://api.deepgram.com/v1/speak?model=${encodeURIComponent(model)}`,
    {
      method: "POST",
      headers: {
        Authorization: `Token ${apiKey}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ text: chunk }),
    },
  );

  if (!response.ok) {
    throw new Error(`Deepgram speech synthesis failed with HTTP ${response.status}`);
  }
  audioParts.push(Buffer.from(await response.arrayBuffer()));
}

const joinedPath = `${outputPath}.joined.mp3`;
await writeFile(joinedPath, Buffer.concat(audioParts));
const ffmpeg = spawnSync(
  "ffmpeg",
  ["-y", "-v", "error", "-i", joinedPath, "-c:a", "libmp3lame", "-b:a", "96k", outputPath],
  { encoding: "utf8" },
);
await unlink(joinedPath);
if (ffmpeg.status !== 0) {
  throw new Error(`Narration concatenation failed: ${ffmpeg.stderr.trim()}`);
}

console.log(JSON.stringify({ outputPath, model, characters: narration.length, chunks: audioParts.length }));
