import { Dialog, DialogButton } from "./Dialog";
import { Icon, type IconName } from "./Icon";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./SignalPathDialog.css";

const STAGES: {
  index: string;
  title: string;
  value: string;
  detail: string;
  icon: IconName;
  badge?: string;
}[] = [
  {
    index: "01",
    title: "Source",
    value: "STREAM",
    detail: "Lossy source stream · quality not resolved",
    icon: "headphones",
    badge: "STREAM",
  },
  {
    index: "02",
    title: "DSP & decoding",
    value: "PCM · unknown depth",
    detail: "Application decode · EQ off · tone off · crossfade off",
    icon: "graphic-eq",
    badge: "NO DSP",
  },
];

/**
 * Audio signal path — port of `SignalPathPortDialog`: five pipeline stages, the
 * fidelity/DSP score card and the signal-health list.
 *
 * Source and endpoint values are only known once the native audio engine
 * negotiates them; the dialog says "not resolved" instead of inventing values.
 */
export function SignalPathDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { player, currentTrack } = usePlayer();
  const { settings } = useUi();
  const live = currentTrack !== null;

  return (
    <Dialog
      open={open}
      wide
      title="Audio signal path"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Close</DialogButton>}
    >
      <div className="signal-dialog">
        <div className="signal-head">
          <div>
            <h3>Playback pipeline overview</h3>
            <p>{currentTrack?.title ?? "Nothing playing"}</p>
          </div>
          <span className={live ? "signal-live" : "signal-idle"}>{live ? "LIVE" : "IDLE"}</span>
        </div>

        <div className="signal-track">
          <span className="signal-track-badge">
            <Icon name="graphic-eq" size={19} />
          </span>
          <div>
            <span className="signal-track-title truncate">{currentTrack?.title ?? "Nothing playing"}</span>
            <span className="signal-track-sub">Audio engine idle · not negotiated</span>
          </div>
        </div>

        {STAGES.map((stage) => (
          <SignalStage key={stage.index} {...stage} />
        ))}

        <SignalStage
          index="03"
          title="Volume control"
          value={`Application volume · ${player.volume}%`}
          detail="Software volume in the desktop engine"
          icon="volume-up"
        />
        <SignalStage
          index="04"
          title="Output engine"
          value="Windows audio output"
          detail="Not negotiated yet"
          icon="tune"
          badge={settings.preferredOutput === "exclusive" ? "EXCLUSIVE" : "SHARED"}
        />
        <SignalStage
          index="05"
          title="Output device"
          value="Default audio device"
          detail="Endpoint format not queried"
          icon="smart-display"
        />

        <div className="signal-scores">
          <div className="signal-score">
            <span className="signal-score-label">Fidelity</span>
            <span className="signal-score-value">—</span>
            <span className="signal-score-sub">Not resolved</span>
          </div>
          <div className="signal-score">
            <span className="signal-score-label">DSP</span>
            <span className="signal-score-value">OFF</span>
            <span className="signal-score-sub">No extra processing</span>
          </div>
        </div>

        <h4 className="signal-health-title">Signal health</h4>
        <HealthRow label="Stream" value="Not resolved" />
        <HealthRow label="Channel layout" value="Not negotiated" />
        <HealthRow label="Resampling" value="Not measured" />
        <HealthRow label="Glitches / underruns" value="Not measured" />

        <p className="signal-note">
          Source and output values come from the active stream and the negotiated Windows endpoint.
          Neither is connected in this UI-only build.
        </p>
      </div>
    </Dialog>
  );
}

function SignalStage({
  index,
  title,
  value,
  detail,
  icon,
  badge,
}: {
  index: string;
  title: string;
  value: string;
  detail: string;
  icon: IconName;
  badge?: string;
}) {
  return (
    <div className="signal-stage">
      <div className="signal-stage-rail">
        <span className="signal-stage-dot">
          <Icon name={icon} size={16} />
        </span>
        <span className="signal-stage-line" aria-hidden="true" />
      </div>
      <div className="signal-stage-card">
        <div className="signal-stage-head">
          <span className="signal-stage-name">
            {index} {title.toUpperCase()}
          </span>
          {badge ? <span className="signal-stage-badge">{badge}</span> : null}
        </div>
        <span className="signal-stage-value truncate">{value}</span>
        <span className="signal-stage-detail">{detail}</span>
      </div>
    </div>
  );
}

function HealthRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="signal-health-row">
      <span>{label}</span>
      <span>{value}</span>
    </div>
  );
}
