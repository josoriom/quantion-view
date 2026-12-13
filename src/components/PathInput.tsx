import { memo, useState } from "react";
import type { Header } from "quantion";
import { useAppDispatch } from "../context/context";
import type { SamplesState } from "../context/reducer";
import { isUploadFolder } from "../ms/uploads";
import { forgetSiteHeaders, readSiteHeaders, saveSiteHeaders, toSite } from "../ms/requestHeaders";
import { PathModal } from "./PathModal";
import { isLocalPath } from "../ms/listSamples";
import { open } from "@tauri-apps/plugin-dialog";

interface PathInputProps {
  path: string;
  saved: string[];
  failure: SamplesState | null;
}

export const PathInput = memo(function PathInput({ path, saved, failure }: PathInputProps) {
  const dispatch = useAppDispatch();
  const [modalOpen, setModalOpen] = useState(false);
  const [armed, setArmed] = useState(true);
  const clean = path.trim();
  const known = saved.includes(clean);
  const local = isLocalPath(clean);
  const hasHeaders = readSiteHeaders(clean) !== null;
  const askable = failure !== null && failure.path === clean && toSite(clean).length > 0 && !isUploadFolder(clean);
  const showsModal = modalOpen || (askable && armed);

  function close() {
    setModalOpen(false);
    setArmed(false);
  }

  function reload() {
    setArmed(true);
    dispatch({ type: "reloadSamples" });
  }

  function save(headers: Header[], remember: boolean) {
    if (!known) dispatch({ type: "addPath", path: clean });
    saveSiteHeaders(clean, headers, remember);
    reload();
  }

  async function browse() {
    const picked = await open({ directory: true, multiple: false, defaultPath: local ? clean : undefined });
    if (typeof picked !== "string") return;
    setArmed(true);
    dispatch({ type: "setPath", path: picked });
  }

  function addOrEdit() {
    if (!local) {
      setModalOpen(true);
      return;
    }
    if (!known) dispatch({ type: "addPath", path: clean });
    reload();
  }

  function remove() {
    dispatch({ type: "removePath", path: clean });
    const site = toSite(clean);
    const sharesSite = saved.some((url) => url !== clean && toSite(url) === site);
    if (!sharesSite) forgetSiteHeaders(clean);
  }

  return (
    <div className="path-input">
      <div className="path-input-row">
        <span className="path-input-label">Data folder (path or URL)</span>
        <input
          type="text"
          value={path}
          placeholder="/Volumes/Drive/data  or  https://…"
          spellCheck={false}
          onChange={(event) => {
            setArmed(false);
            dispatch({ type: "setPath", path: event.target.value });
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") setArmed(true);
          }}
        />
        <button
          type="button"
          className={hasHeaders ? "path-button active" : "path-button"}
          title={
            local
              ? "Save this folder"
              : known
                ? "Edit the headers for this URL"
                : "Save this URL, with headers if it needs a token"
          }
          disabled={clean.length === 0 || isUploadFolder(clean) || (local && known)}
          onClick={addOrEdit}
        >
          +
        </button>
        <button type="button" className="path-button" title="Choose a folder on this computer or a drive" onClick={() => void browse()}>
          📁
        </button>
        <button
          type="button"
          className="path-button"
          title="Remove from saved"
          disabled={!known}
          onClick={remove}
        >
          −
        </button>
        <button
          type="button"
          className="reload-button"
          title="Reload files"
          onClick={reload}
        >
          ⟳
        </button>
      </div>

      {saved.length > 0 && (
        <div className="path-saved">
          <span className="path-saved-label">Saved</span>
          <select
            className="path-select"
            value={known ? clean : ""}
            onChange={(event) => {
              setArmed(true);
              dispatch({ type: "setPath", path: event.target.value });
            }}
          >
            {!known && <option value="">Not saved yet</option>}
            {saved.map((url) => (
              <option key={url} value={url}>
                {url}
              </option>
            ))}
          </select>
        </div>
      )}

      {showsModal && (
        <PathModal
          link={clean}
          isSaved={known}
          failure={askable ? (failure?.message ?? "the request failed") : null}
          onClose={close}
          onSave={save}
        />
      )}
    </div>
  );
});
