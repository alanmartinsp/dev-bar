// Ferramentas de release, sem dependências.
//
//   node scripts/release.mjs set-version 0.3.0
//   node scripts/release.mjs check
//   node scripts/release.mjs manifest <instalador.exe> <saida/latest.json>
//
// A versão é a mesma em todos os arquivos, e toda versão precisa de notas em
// `release-notes/<versão>.md`.

import { createHash, createPublicKey, verify } from "node:crypto";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { pathToFileURL } from "node:url";

const REPO = "https://github.com/alanmartinsp/dev-bar";
const NOTES_DIR = "release-notes";
/** Quantas versões de notas vão no `latest.json`, para quem pulou algumas. */
const MAX_NOTES = 10;
const VERSION = /^\d+\.\d+\.\d+$/;

const read = (path) => readFileSync(path, "utf8");

/** Onde a versão está escrita: arquivo e expressão com a versão no grupo 2. */
const PLACES = [
  ["package.json", /^(\s*"version": ")([^"]+)(")/m],
  ["package-lock.json", /^(\s*"version": ")([^"]+)(")/m],
  ["package-lock.json", /("": \{\s*"name": "dev-bar",\s*"version": ")([^"]+)(")/],
  ["src-tauri/tauri.conf.json", /^(\s*"version": ")([^"]+)(")/m],
  ["src-tauri/Cargo.toml", /^(version = ")([^"]+)(")/m],
  ["src-tauri/Cargo.lock", /(name = "dev-bar"\r?\nversion = ")([^"]+)(")/],
];

function setVersion(version) {
  if (!VERSION.test(version ?? "")) throw new Error(`versão inválida: ${version}`);
  for (const [file, pattern] of PLACES) {
    const text = read(file);
    if (!pattern.test(text)) throw new Error(`versão não encontrada em ${file}`);
    writeFileSync(
      file,
      text.replace(pattern, (_, before, _old, after) => before + version + after),
    );
  }
}

/** Compara versões `x.y.z` número a número. */
export function compareVersions(a, b) {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
}

/** Confere a versão em todos os arquivos e as notas dela; devolve a versão. */
function check() {
  const found = PLACES.map(([file, pattern]) => [file, pattern.exec(read(file))?.[2]]);
  const version = found[0][1];
  const different = found.filter(([, v]) => v !== version);
  if (different.length) {
    throw new Error(`versões diferentes de ${version}: ${JSON.stringify(different)}`);
  }
  if (!VERSION.test(version)) throw new Error(`versão inválida: ${version}`);
  const notes = `${NOTES_DIR}/${version}.md`;
  if (!existsSync(notes) || !read(notes).trim()) throw new Error(`faltam as notas em ${notes}`);
  return version;
}

/** Notas até `version`, da mais nova para a mais antiga, em seções `## x.y.z`. */
export function joinNotes(files, version) {
  return files
    .filter(([v, text]) => VERSION.test(v) && compareVersions(v, version) <= 0 && text.trim())
    .sort(([a], [b]) => compareVersions(b, a))
    .slice(0, MAX_NOTES)
    .map(([v, text]) => {
      // `## ` separa as versões, então dentro das notas vira subtítulo.
      const body = text.trim().replace(/^#{1,2} /gm, "### ");
      return `## ${v}\n${body}`;
    })
    .join("\n\n");
}

/** Partes de uma assinatura ou chave do minisign. */
const unpack = (base64) => {
  const raw = Buffer.from(base64, "base64");
  return {
    algorithm: raw.toString("latin1", 0, 2),
    keyId: raw.subarray(2, 10),
    data: raw.subarray(10),
  };
};

/**
 * Confere se o instalador foi assinado com o par da chave pública do app. Uma
 * chave trocada no CI publicaria uma versão que nenhuma cópia aceitaria.
 */
export function verifySignature(bytes, sigFile, pubkey) {
  const decode = (text) => Buffer.from(text.trim(), "base64").toString("utf8").split(/\r?\n/);
  const key = unpack(decode(pubkey)[1]);
  const lines = decode(sigFile);
  const sig = unpack(lines[1]);
  if (!key.keyId.equals(sig.keyId)) throw new Error("assinado com outra chave");
  if (sig.algorithm !== "ED") throw new Error(`algoritmo inesperado: ${sig.algorithm}`);
  const spki = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.data]);
  const publicKey = createPublicKey({ key: spki, format: "der", type: "spki" });
  const hash = createHash("blake2b512").update(bytes).digest();
  if (!verify(null, hash, publicKey, sig.data)) throw new Error("assinatura inválida");
  const trusted = Buffer.from(lines[2].replace("trusted comment: ", ""), "utf8");
  const global = Buffer.from(lines[3], "base64");
  if (!verify(null, Buffer.concat([sig.data, trusted]), publicKey, global)) {
    throw new Error("comentário da assinatura inválido");
  }
}

function manifest(installer, output) {
  const version = check();
  const name = basename(installer);
  if (!name.includes(`_${version}_`)) throw new Error(`${name} não é da versão ${version}`);
  const signature = read(`${installer}.sig`).trim();
  const { pubkey } = JSON.parse(read("src-tauri/tauri.conf.json")).plugins.updater;
  verifySignature(readFileSync(installer), signature, pubkey);
  const notes = readdirSync(NOTES_DIR)
    .filter((f) => f.endsWith(".md"))
    .map((f) => [f.slice(0, -3), read(`${NOTES_DIR}/${f}`)]);
  const latest = {
    version,
    notes: joinNotes(notes, version),
    pub_date: new Date().toISOString(),
    platforms: {
      "windows-x86_64": { signature, url: `${REPO}/releases/download/v${version}/${name}` },
    },
  };
  writeFileSync(output, `${JSON.stringify(latest, null, 2)}\n`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [command, ...args] = process.argv.slice(2);
  try {
    if (command === "set-version") setVersion(args[0]);
    else if (command === "check") console.log(check());
    else if (command === "manifest" && args.length === 2) manifest(...args);
    else throw new Error("use: set-version <x.y.z> | check | manifest <exe> <latest.json>");
  } catch (e) {
    console.error(`erro: ${e.message}`);
    process.exit(1);
  }
}
