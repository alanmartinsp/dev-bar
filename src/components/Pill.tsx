type PillProps = {
  repo: string;
  branch: string;
  status: string;
};

/** Pílula em repouso: projeto, branch e status do projeto atual. */
export function Pill({ repo, branch, status }: PillProps) {
  return (
    <div className="pill" role="status" aria-label={`${repo}, branch ${branch}, ${status}`}>
      <span className="pill__dot" aria-hidden="true" />
      <span className="pill__repo">{repo}</span>
      <span className="pill__branch">{branch}</span>
      <span className="pill__status">{status}</span>
    </div>
  );
}
