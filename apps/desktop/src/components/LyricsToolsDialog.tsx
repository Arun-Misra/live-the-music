import { Dialog, DialogButton } from "./Dialog";
import { Icon } from "./Icon";
import "./LyricsToolsDialog.css";

const SOURCE_OPTIONS = ["Synced lyrics", "Plain lyrics", "Manual"] as const;

export type LyricsSettingsDialogProps = {
  open?: boolean;
  source: string;
  onSource: (source: string) => void;
  fontScale: number;
  onFontScale: (scale: number) => void;
  translated: boolean;
  onTranslated: (value: boolean) => void;
  romanized?: boolean;
  onRomanized?: (value: boolean) => void;
  onClose?: () => void;
  onDismiss?: () => void;
};

/**
 * Lyrics options — port of `LyricsSettingsPortDialog`: lyrics source picker,
 * text-size slider, translate and romanize toggles.
 */
export function LyricsSettingsDialog({
  open = true,
  source,
  onSource,
  fontScale,
  onFontScale,
  translated,
  onTranslated,
  romanized = false,
  onRomanized = () => {},
  onClose,
  onDismiss,
}: LyricsSettingsDialogProps) {
  const close = onClose ?? onDismiss ?? (() => {});

  const handleTranslated = (value: boolean) => {
    onTranslated(value);
    if (value) onRomanized(false);
  };

  const handleRomanized = (value: boolean) => {
    onRomanized(value);
    if (value) onTranslated(false);
  };

  return (
    <Dialog open={open} title="Lyrics Options" onClose={close} wide>
      <div className="lyrics-tools-head">
        <span className="lyrics-tools-icon">
          <Icon name="lyrics" size={28} />
        </span>
      </div>
      <div className="lyrics-tools-card">
        <p className="lyrics-tools-section">LYRICS SOURCE</p>
        {SOURCE_OPTIONS.map((option) => (
          <button
            key={option}
            type="button"
            className={
              source === option
                ? "lyrics-tools-source-row selected"
                : "lyrics-tools-source-row"
            }
            onClick={() => onSource(option)}
          >
            <span className="lyrics-tools-source-label">{option}</span>
            {source === option ? (
              <span className="lyrics-tools-check" aria-hidden="true">
                ✓
              </span>
            ) : null}
            <span className="lyrics-tools-select">SELECT</span>
          </button>
        ))}

        <hr className="lyrics-tools-divider" />

        <div className="lyrics-tools-size">
          <div className="lyrics-tools-size-head">
            <span className="lyrics-tools-size-label">
              Text size · {Math.round(fontScale * 100)}%
            </span>
            {fontScale !== 1 ? (
              <button
                type="button"
                className="lyrics-tools-reset"
                onClick={() => onFontScale(1)}
              >
                RESET
              </button>
            ) : null}
          </div>
          <div className="lyrics-tools-size-row">
            <span className="lyrics-tools-size-a small">A</span>
            <input
              type="range"
              className="lyrics-tools-slider"
              min={0.7}
              max={1.5}
              step={0.01}
              value={fontScale}
              aria-label="Lyrics text size"
              onChange={(event) => onFontScale(Number(event.target.value))}
            />
            <span className="lyrics-tools-size-a large">A</span>
          </div>
        </div>

        <hr className="lyrics-tools-divider" />

        <button
          type="button"
          className="lyrics-tools-toggle-row"
          onClick={() => {
            onTranslated(!translated);
            if (!translated) onRomanized(false);
          }}
        >
          <span className="lyrics-tools-toggle-icon">
            <Icon name="translate" size={22} />
          </span>
          <span className="lyrics-tools-toggle-text">
            <span className="lyrics-tools-toggle-title">Translate lyrics</span>
            <span className="lyrics-tools-toggle-sub">
              Show translated line below original
            </span>
          </span>
          <span
            role="switch"
            aria-checked={translated}
            tabIndex={0}
            className={
              translated
                ? "lyrics-tools-switch on"
                : "lyrics-tools-switch"
            }
            onClick={(event) => {
              event.stopPropagation();
              handleTranslated(!translated);
            }}
            onKeyDown={(event) => {
              if (event.key === " " || event.key === "Enter") {
                event.preventDefault();
                handleTranslated(!translated);
              }
            }}
          />
        </button>

        <hr className="lyrics-tools-divider" />

        <button
          type="button"
          className="lyrics-tools-toggle-row"
          onClick={() => {
            onRomanized(!romanized);
            if (!romanized) onTranslated(false);
          }}
        >
          <span className="lyrics-tools-toggle-icon">
            <Icon name="language" size={22} />
          </span>
          <span className="lyrics-tools-toggle-text">
            <span className="lyrics-tools-toggle-title">Romanize lyrics</span>
            <span className="lyrics-tools-toggle-sub">
              Show pronunciation preview
            </span>
          </span>
          <span
            role="switch"
            aria-checked={romanized}
            tabIndex={0}
            className={
              romanized ? "lyrics-tools-switch on" : "lyrics-tools-switch"
            }
            onClick={(event) => {
              event.stopPropagation();
              handleRomanized(!romanized);
            }}
            onKeyDown={(event) => {
              if (event.key === " " || event.key === "Enter") {
                event.preventDefault();
                handleRomanized(!romanized);
              }
            }}
          />
        </button>
      </div>

      <button type="button" className="lyrics-tools-done" onClick={close}>
        Done
      </button>
      <p className="lyrics-tools-footnote">
        Provider, translation and romanization controls are local preview
        settings.
      </p>
    </Dialog>
  );
}

export type LyricsShareDialogProps = {
  open?: boolean;
  onClose?: () => void;
  onDismiss?: () => void;
};

/**
 * Share card preview — port of `LyricsSharePortDialog`.
 */
export function LyricsShareDialog({
  open = true,
  onClose,
  onDismiss,
}: LyricsShareDialogProps) {
  const close = onClose ?? onDismiss ?? (() => {});

  return (
    <Dialog open={open} title="Share lyrics" onClose={close}>
      <div className="lyrics-share-card">
        <div className="lyrics-share-top">
          <p className="lyrics-share-eyebrow">A MOMENT APART</p>
          <p className="lyrics-share-line">I've been dreaming all my life</p>
          <p className="lyrics-share-sub">A moment apart</p>
        </div>
        <div className="lyrics-share-bottom">
          <p className="lyrics-share-artist">ODESZA</p>
          <p className="lyrics-share-brand">LASTWAVE</p>
        </div>
      </div>
      <p className="lyrics-tools-footnote">
        Share-card preview only. Image rendering, clipboard and system share are
        not connected.
      </p>
      <div className="lyrics-share-actions">
        <DialogButton onClick={close}>Close</DialogButton>
      </div>
    </Dialog>
  );
}

// Compatibility aliases for the Compose names.
export const LyricsSettingsPortDialog = LyricsSettingsDialog;
export const LyricsSharePortDialog = LyricsShareDialog;
export const LyricsToolsDialog = LyricsSettingsDialog;
export default LyricsSettingsDialog;