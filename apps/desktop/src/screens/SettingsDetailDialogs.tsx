import { useState } from "react";
import { Dialog, DialogButton } from "../components/Dialog";
import { Icon } from "../components/Icon";
import { SwitchRow, SectionLabel } from "./SettingsControls";
import { useUi } from "../state/ui";

/**
 * Detail dialogs from `SettingsDetailPort`: addon endpoint, storage paths,
 * Last.fm credentials, the preview equalizer, the module catalogue and active
 * downloads. All of them are UI previews; the native bridges are not connected.
 */

export function AddonDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { toast } = useUi();
  const [url, setUrl] = useState("http://127.0.0.1:8317");
  const [secret, setSecret] = useState("");
  const [status, setStatus] = useState<string | null>(null);

  return (
    <Dialog
      open={open}
      title="Lossless addon"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      <label className="text-field">
        <span className="text-field-label">Addon base URL</span>
        <input value={url} onChange={(event) => setUrl(event.target.value)} />
      </label>
      <label className="text-field">
        <span className="text-field-label">Signing secret (optional)</span>
        <input value={secret} onChange={(event) => setSecret(event.target.value)} />
      </label>
      <p className="settings-note">
        Quality presets live under Engine &amp; account. The addon resolves lossless streams and
        metadata in the desktop backend.
      </p>
      <button
        type="button"
        className="btn btn-filled settings-stretch"
        onClick={() => {
          setStatus("Test connection needs the native addon client");
          toast("The addon client is not connected in this build");
        }}
      >
        Test connection
      </button>
      {status ? <p className="settings-note">{status}</p> : null}
    </Dialog>
  );
}

export function StorageDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { toast } = useUi();
  const [dir, setDir] = useState("Downloads/LastWave");
  const [ffmpeg, setFfmpeg] = useState("");

  return (
    <Dialog
      open={open}
      title="Storage"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      <label className="text-field">
        <span className="text-field-label">Download folder</span>
        <input value={dir} onChange={(event) => setDir(event.target.value)} />
      </label>
      <label className="text-field">
        <span className="text-field-label">FFmpeg path (blank = bundled)</span>
        <input value={ffmpeg} onChange={(event) => setFfmpeg(event.target.value)} />
      </label>
      <button
        type="button"
        className="btn btn-outlined settings-stretch"
        onClick={() => toast("Opening the download folder needs the native shell")}
      >
        Open download folder
      </button>
      <p className="settings-note">
        Folder paths are applied by the native download engine, which is not connected here.
      </p>
    </Dialog>
  );
}

export function LastFmDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { settings, updateSettings, toast } = useUi();
  const [apiKey, setApiKey] = useState("");
  const [secret, setSecret] = useState("");
  const [token, setToken] = useState("");

  return (
    <Dialog
      open={open}
      title="Last.fm"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      <div className="settings-status-row">
        <span>Status</span>
        <span>Not connected</span>
      </div>
      <button
        type="button"
        className="btn btn-outlined settings-stretch"
        onClick={() => toast("Last.fm connection needs the native scrobbler")}
      >
        Test connection
      </button>
      <label className="text-field">
        <span className="text-field-label">API key</span>
        <input value={apiKey} onChange={(event) => setApiKey(event.target.value)} />
      </label>
      <label className="text-field">
        <span className="text-field-label">Shared secret</span>
        <input value={secret} onChange={(event) => setSecret(event.target.value)} />
      </label>
      <label className="text-field">
        <span className="text-field-label">Paste token from the callback URL</span>
        <input value={token} onChange={(event) => setToken(event.target.value)} />
      </label>
      <SwitchRow
        title="Scrobble plays"
        subtitle="Send qualified plays to Last.fm"
        checked={settings.scrobbleLastFm}
        onChange={(checked) => updateSettings({ scrobbleLastFm: checked })}
      />
      <p className="settings-note">
        Web authorisation, credential storage and scrobbling run in the native backend.
      </p>
    </Dialog>
  );
}

const BANDS = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

export function EqualizerDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [enabled, setEnabled] = useState(false);
  const [preamp, setPreamp] = useState(0);
  const [bands, setBands] = useState<number[]>(() => BANDS.map(() => 0));

  return (
    <Dialog
      open={open}
      wide
      title="Equalizer"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      <SwitchRow
        title="Enable AutoEQ"
        subtitle="Apply the selected headphone compensation curve"
        checked={enabled}
        onChange={setEnabled}
      />
      <div className="settings-status-row">
        <span>Headphone profile</span>
        <span>Generic over-ear · Preview</span>
      </div>
      <SectionLabel>Preamp · {preamp} dB</SectionLabel>
      <input
        type="range"
        className="settings-band-slider"
        min={-12}
        max={12}
        value={preamp}
        onChange={(event) => setPreamp(Number(event.target.value))}
      />
      <div className="settings-bands">
        {BANDS.map((label, index) => (
          <label className="settings-band" key={label}>
            <span>{label}</span>
            <input
              type="range"
              min={-12}
              max={12}
              value={bands[index]}
              aria-label={`${label} Hz`}
              onChange={(event) => {
                const value = Number(event.target.value);
                setBands((current) => current.map((entry, position) => (position === index ? value : entry)));
              }}
            />
            <span className="settings-band-value">
              {bands[index] > 0 ? "+" : ""}
              {bands[index]}
            </span>
          </label>
        ))}
      </div>
      <p className="settings-note">
        These sliders demonstrate the Android equalizer layout; no DSP is applied in this build.
      </p>
    </Dialog>
  );
}

const MODULES = ["Lyrics", "Scrobbling", "Metadata provider", "Local artwork", "Last.fm"];

export function ModulesDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { toast } = useUi();
  const [enabled, setEnabled] = useState<string[]>(["Lyrics", "Scrobbling"]);

  return (
    <Dialog
      open={open}
      title="Browse modules"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      {MODULES.map((name) => (
        <SwitchRow
          key={name}
          title={name}
          subtitle="Optional provider module preview"
          checked={enabled.includes(name)}
          onChange={(checked) =>
            setEnabled((current) =>
              checked ? [...current, name] : current.filter((entry) => entry !== name),
            )
          }
        />
      ))}
      <button
        type="button"
        className="btn btn-outlined settings-stretch"
        onClick={() => toast("The module catalogue is not connected")}
      >
        Browse module catalogue
      </button>
      <p className="settings-note">Module installation lives in the native backend.</p>
    </Dialog>
  );
}

export function ManageDownloadsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { toast } = useUi();
  return (
    <Dialog
      open={open}
      title="Manage downloads"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      <div className="settings-status-row">
        <span>Folder</span>
        <span>Downloads/LastWave</span>
      </div>
      <div className="settings-status-row">
        <span>Active download</span>
        <span>Nothing downloading</span>
      </div>
      <div className="settings-inline-actions">
        <button
          type="button"
          className="btn btn-filled"
          onClick={() => toast("Opening the download folder needs the native shell")}
        >
          <Icon name="download" size={16} />
          Open folder
        </button>
        <button type="button" className="btn btn-outlined" onClick={() => toast("Nothing to dismiss")}>
          Dismiss
        </button>
      </div>
      <p className="settings-note">
        The desktop engine exports files; the Downloads screen lists what is on disk. Neither is
        connected in this UI port.
      </p>
    </Dialog>
  );
}
