import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { describe, expect, it } from "vitest";
import { compareVersions, joinNotes, verifySignature } from "./release.mjs";

describe("compareVersions", () => {
  it("compara números, não texto", () => {
    expect(compareVersions("0.10.0", "0.9.0")).toBeGreaterThan(0);
    expect(compareVersions("0.2.1", "0.2.1")).toBe(0);
    expect(compareVersions("0.2.0", "1.0.0")).toBeLessThan(0);
  });
});

describe("joinNotes", () => {
  it("junta da mais nova para a mais antiga, sem futuras nem vazias", () => {
    const files = [
      ["0.9.0", "- nove"],
      ["0.10.0", "- dez"],
      ["0.11.0", "- futura"],
      ["0.8.0", "  "],
      ["README", "- não é versão"],
    ];
    expect(joinNotes(files, "0.10.0")).toBe("## 0.10.0\n- dez\n\n## 0.9.0\n- nove");
  });

  it("títulos das notas não se confundem com versões", () => {
    expect(joinNotes([["0.2.0", "## 0.1.0\n- x"]], "0.2.0")).toBe("## 0.2.0\n### 0.1.0\n- x");
  });
});

describe("verifySignature", () => {
  const b64 = (text) => Buffer.from(text).toString("base64");

  /** Par de chaves e assinatura no formato do minisign. */
  function minisign(bytes, id = 1) {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const raw = publicKey.export({ format: "der", type: "spki" }).subarray(-32);
    const keyId = Buffer.alloc(8, id);
    const pub = Buffer.concat([Buffer.from("Ed"), keyId, raw]).toString("base64");
    const data = sign(null, createHash("blake2b512").update(bytes).digest(), privateKey);
    const sig = Buffer.concat([Buffer.from("ED"), keyId, data]).toString("base64");
    const global = sign(null, Buffer.concat([data, Buffer.from("arquivo")]), privateKey);
    return {
      pubkey: b64(`untrusted comment: chave\n${pub}\n`),
      sig: b64(
        `untrusted comment: x\n${sig}\ntrusted comment: arquivo\n${global.toString("base64")}\n`,
      ),
    };
  }

  const bytes = Buffer.from("instalador");

  it("aceita o arquivo assinado com a chave", () => {
    const { pubkey, sig } = minisign(bytes);
    expect(() => verifySignature(bytes, sig, pubkey)).not.toThrow();
  });

  it("recusa arquivo alterado", () => {
    const { pubkey, sig } = minisign(bytes);
    expect(() => verifySignature(Buffer.from("outro"), sig, pubkey)).toThrow("inválida");
  });

  it("recusa outra chave, mesmo com o mesmo identificador", () => {
    const { sig } = minisign(bytes);
    expect(() => verifySignature(bytes, sig, minisign(bytes, 2).pubkey)).toThrow("outra chave");
    expect(() => verifySignature(bytes, sig, minisign(bytes).pubkey)).toThrow("inválida");
  });
});
