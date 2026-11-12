import { useState } from "react";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { useNavigation } from "../state/navigation";
import "./JamScreen.css";

/**
 * Jam — port of `JamPortScreen`: the teal room hero with a lime queue glyph,
 * create/close room toggle, invite copy, and the join-a-room form.
 *
 * Networking, synchronisation and real invites are not connected in this
 * UI-only port.
 */
export function JamScreen() {
  const { pop } = useNavigation();

  const [hosting, setHosting] = useState(false);
  const [joined, setJoined] = useState(false);
  const [roomCode, setRoomCode] = useState("");
  const [code, setCode] = useState("LW-4821");
  const [inviteCopied, setInviteCopied] = useState(false);

  const inRoom = hosting || joined;

  const copyInvite = async () => {
    try {
      await navigator.clipboard.writeText(code);
    } catch {
      /* clipboard unavailable — still show the local confirmation */
    }
    setInviteCopied(true);
  };

  return (
    <div className="jam-screen">
      <div className="jam-inner">
        <ExpressiveHeader title="Jam" subtitle="Listen together in real time" onBack={pop} />

        <div className="jam-scroll">
          <section className="jam-hero">
            <Icon name="queue-music" size={30} filled />
            <h2>{inRoom ? "Your room is ready" : "Music is better together"}</h2>
            <p>
              {inRoom
                ? "Share this preview room code with your friends."
                : "Listen together and keep everyone on the same beat."}
            </p>

            {inRoom ? (
              <>
                <span className="jam-code">{code}</span>
                <span className="jam-members">YOU · MAYA · ROHAN</span>
                <button type="button" className="btn btn-outlined jam-invite" onClick={copyInvite}>
                  {inviteCopied ? "Invite code copied · preview" : "Copy invite code"}
                </button>
              </>
            ) : null}

            <button
              type="button"
              className="btn btn-filled jam-primary"
              onClick={() => {
                setHosting((value) => !value);
                setJoined(false);
                if (!hosting) setCode("LW-4821");
                else setInviteCopied(false);
              }}
            >
              {hosting ? "Close preview room" : "Create a Jam room"}
            </button>
          </section>

          <h3 className="jam-heading">Join a room</h3>

          <label className="text-field">
            <span className="text-field-label">Enter room code</span>
            <input
              value={roomCode}
              placeholder="LW-0000"
              onChange={(event) => setRoomCode(event.target.value.toUpperCase().slice(0, 8))}
            />
          </label>

          <button
            type="button"
            className="btn btn-outlined jam-join"
            disabled={roomCode.trim().length === 0}
            onClick={() => {
              if (!roomCode.trim()) return;
              setJoined(true);
              setHosting(false);
              setCode(roomCode.trim());
            }}
          >
            Join preview room
          </button>

          {joined ? (
            <p className="jam-joined">
              Joined room {code} · local preview state
            </p>
          ) : null}

          <p className="jam-footnote">
            Jam networking, synchronisation and real invites are not connected in this UI-only port.
          </p>
        </div>
      </div>
    </div>
  );
}
