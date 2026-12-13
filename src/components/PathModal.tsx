import { useEffect, useRef, useState, type FormEvent } from "react";
import type { Header } from "quantion";
import { readSiteHeaders } from "../ms/requestHeaders";

interface PathModalProps {
  link: string;
  isSaved: boolean;
  failure: string | null;
  onClose: () => void;
  onSave: (headers: Header[], remember: boolean) => void;
}

interface Row {
  key: number;
  choice: string;
  name: string;
  value: string;
}

const otherChoice = "other";
const commonNames = ["Authorization", "X-API-Key", "X-Auth-Token", "Accept"];
const valueHints: Record<string, string> = {
  Authorization: "Bearer …",
  Accept: "application/json",
};

let nextKey = 1;

function newRow(name: string, value = ""): Row {
  const choice = commonNames.includes(name) ? name : otherChoice;
  return { key: nextKey++, choice, name, value };
}

export function PathModal({ link, isSaved, failure, onClose, onSave }: PathModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const [rows, setRows] = useState(() => {
    const saved = (readSiteHeaders(link)?.headers ?? []).map((header) => newRow(header.name, header.value));
    return saved.length === 0 && failure !== null ? [newRow("Authorization")] : saved;
  });
  const [remember, setRemember] = useState(() => readSiteHeaders(link)?.remember ?? false);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    dialogRef.current?.showModal();
  }, []);

  function changeRow(key: number, change: Partial<Row>) {
    setRows((current) => current.map((row) => (row.key === key ? { ...row, ...change } : row)));
  }

  function pickName(key: number, choice: string) {
    changeRow(key, { choice, name: choice === otherChoice ? "" : choice });
  }

  function onSubmit(event: FormEvent) {
    event.preventDefault();
    const headers = rows.map((row) => ({ name: row.name.trim(), value: row.value.trim() }));
    if (headers.some((header) => header.name.length === 0 || header.value.length === 0)) {
      setProblem("Every header needs a name and a value. Remove the empty ones with ×.");
      return;
    }
    onSave(headers, remember);
    dialogRef.current?.close();
  }

  return (
    <dialog ref={dialogRef} className="convert-modal" onClose={onClose}>
      <form className="convert-body" onSubmit={onSubmit}>
        <header className="convert-head">
          <h2 className="convert-title">
            {failure !== null ? "Could not open this URL" : isSaved ? "Headers for this URL" : "Save this URL"}
          </h2>
          <button type="button" className="inspect-close" title="Close" onClick={() => dialogRef.current?.close()}>
            ×
          </button>
        </header>

        {failure !== null && (
          <p className="banner banner-error">
            {failure}. If the server needs a token, add the headers and save to try again.
          </p>
        )}

        <label className="config-field">
          <span className="config-label">Data folder URL</span>
          <input type="text" className="headers-mono" value={link} readOnly />
        </label>

        <div className="headers-list">
          <span className="config-label">Headers (optional)</span>
          {rows.length === 0 && (
            <p className="convert-sub">None. Add one if the server needs a token.</p>
          )}
          {rows.map((row) => (
            <div key={row.key} className="headers-row">
              <select
                aria-label="Header name"
                value={row.choice}
                onChange={(event) => pickName(row.key, event.target.value)}
              >
                {commonNames.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
                <option value={otherChoice}>Other…</option>
              </select>
              {row.choice === otherChoice && (
                <input
                  type="text"
                  className="headers-mono headers-name"
                  aria-label="Custom header name"
                  autoComplete="off"
                  spellCheck={false}
                  placeholder="X-Header-Name"
                  value={row.name}
                  onChange={(event) => changeRow(row.key, { name: event.target.value })}
                />
              )}
              <input
                type="text"
                className="headers-mono headers-value"
                aria-label="Header value"
                autoComplete="off"
                spellCheck={false}
                placeholder={valueHints[row.choice] ?? "value"}
                value={row.value}
                onChange={(event) => changeRow(row.key, { value: event.target.value })}
              />
              <button
                type="button"
                className="inspect-close"
                title="Remove this header"
                onClick={() => setRows((current) => current.filter((item) => item.key !== row.key))}
              >
                ×
              </button>
            </div>
          ))}
          <button
            type="button"
            className="run-button ghost headers-add"
            onClick={() => setRows((current) => [...current, newRow(current.length === 0 ? "Authorization" : "X-API-Key")])}
          >
            + Add header
          </button>
          {rows.length > 0 && (
            <p className="convert-sub">
              Use the full value, e.g. <code>Authorization: Bearer &lt;token&gt;</code>
            </p>
          )}
        </div>

        {rows.length > 0 && (
          <label className="config-check">
            <input type="checkbox" checked={remember} onChange={(event) => setRemember(event.target.checked)} />
            <span>Remember the headers in this browser. Otherwise kept until the page reloads.</span>
          </label>
        )}

        {problem && <p className="banner banner-error">{problem}</p>}

        <div className="headers-actions">
          <button type="submit" className="run-button">
            {failure !== null ? "Save and retry" : "Save"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
