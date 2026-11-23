type PillProps = {
  repo: string;
  branch: string;
  status: string;
  /** Texto extra mostrado ao passar o mouse (ex.: detalhe de um erro). */
  title?: string;
};

/** Pílula em repouso: projeto, branch e status do projeto atual. */
export function Pill({ repo, branch, status, title }: PillProps) {
  return (
    <div
      className="pill"
      role="status"
      title={title}
      aria-label={`${repo}, branch ${branch}, ${status}`}
    >
      <span className="pill__dot" aria-hidden="true" />
      <span className="pill__repo">{repo}</span>
      <span className="pill__branch">{branch}</span>
      <span className="pill__status">{status}</span>
    </div>
  );
}
