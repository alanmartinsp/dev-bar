import { useEffect, useState } from "react";
import { api, errorText, type FolderInfo, type Repo, type RepoInput } from "../api";

/** O formulário edita um repo existente ou cadastra uma pasta recém-validada. */
export type FormTarget = { kind: "new"; info: FolderInfo } | { kind: "edit"; repo: Repo };

function initialInput(target: FormTarget): RepoInput {
  if (target.kind === "edit") {
    const {
      id: _id,
      created_at: _created,
      missing: _missing,
      default_page_url: _defaultPage,
      ...input
    } = target.repo;
    return input;
  }
  const { info } = target;
  return {
    name: info.name,
    path: info.path,
    remote_url: info.remote_url,
    page_url: null,
    group_id: null,
    default_branch: info.default_branch ?? "main",
    pinned: false,
  };
}

/**
 * Rascunho do cadastro de um repo: campos, comandos ao abrir (T33) e o
 * salvamento. `dirty` diz se há algo diferente do que está gravado.
 */
export function useRepoDraft(target: FormTarget, onSaved: (repo: Repo) => void) {
  const [saved, setSaved] = useState<RepoInput>(() => initialInput(target));
  const [input, setInput] = useState<RepoInput>(saved);
  const [savedCommands, setSavedCommands] = useState<string[]>([]);
  const [commands, setCommands] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const editId = target.kind === "edit" ? target.repo.id : null;
  useEffect(() => {
    if (editId === null) return;
    api
      .getRepoCommands(editId)
      .then((list) => {
        setSavedCommands(list);
        setCommands(list);
      })
      .catch((e) => setError(errorText(e)));
  }, [editId]);

  const set = <K extends keyof RepoInput>(key: K, value: RepoInput[K]) =>
    setInput((prev) => ({ ...prev, [key]: value }));

  const dirty =
    JSON.stringify(input) !== JSON.stringify(saved) ||
    JSON.stringify(commands) !== JSON.stringify(savedCommands);

  const discard = () => {
    setInput(saved);
    setCommands(savedCommands);
    setError(null);
  };

  const save = async () => {
    setSaving(true);
    setError(null);
    try {
      const repo =
        target.kind === "edit"
          ? await api.updateRepo(target.repo.id, input)
          : await api.createRepo(input);
      await api.setRepoCommands(repo.id, commands);
      // O núcleo normaliza o link (ex.: acrescenta `https://`).
      const stored = { ...input, page_url: repo.page_url };
      setSaved(stored);
      setInput(stored);
      setSavedCommands(commands);
      onSaved(repo);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setSaving(false);
    }
  };

  return { input, set, commands, setCommands, dirty, discard, save, saving, error, setError };
}
