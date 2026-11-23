import { useEffect, useRef, useState } from "react";

type SwitcherProps = {
  onClose: () => void;
};

/**
 * Trocador provisório (T04): só o campo de busca com foco de teclado.
 * A lista de projetos chega na T19.
 */
export function Switcher({ onClose }: SwitcherProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  return (
    <div className="switcher">
      <input
        ref={inputRef}
        className="switcher__search"
        placeholder="Buscar projeto…"
        aria-label="Buscar projeto"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          }
        }}
      />
    </div>
  );
}
