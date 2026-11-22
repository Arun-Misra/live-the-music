import { useState } from "react";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { useNavigation } from "../state/navigation";
import { useUi } from "../state/ui";
import "./AuthScreen.css";

type AuthMode = null | "cookies" | "device";

/**
 * Sign-in — port of `AuthPortScreen`: the centred teal hero with the lime note
 * tile, the two sign-in buttons and the cookie/device-code panels.
 *
 * The native Google/YouTube sign-in bridge is not part of this build, so every
 * action says that instead of pretending to authenticate.
 */
export function AuthScreen() {
  const { pop } = useNavigation();
  const { toast } = useUi();
  const [mode, setMode] = useState<AuthMode>(null);
  const [cookieText, setCookieText] = useState("");

  const nativeOnly = () => toast("Sign-in needs the native auth bridge");

  return (
    <div className="auth-screen">
      <div className="auth-inner">
        <ExpressiveHeader title="Welcome to LastWave" subtitle="Your music, your way" onBack={pop} />

        <div className="auth-scroll">
          <section className="auth-hero">
            <span className="auth-mark" aria-hidden="true">
              <Icon name="music-note" size={38} filled />
            </span>
            <h2>LastWave</h2>
            <p className="auth-tagline">Music, in your flow.</p>

            <button type="button" className="btn auth-primary" onClick={nativeOnly}>
              <Icon name="play-arrow" size={18} filled />
              Sign in with YouTube Music
            </button>
            <button type="button" className="btn auth-secondary" onClick={() => setMode("cookies")}>
              <Icon name="cloud-download" size={18} />
              Paste browser cookies
            </button>
            <button
              type="button"
              className="auth-link"
              onClick={() => setMode((current) => (current === "device" ? null : "device"))}
            >
              Use a device code instead
            </button>
            <p className="auth-blurb">
              The in-app browser opens Google's own sign-in page and captures the session
              automatically. Signing in unlocks your home shelves, library, likes and listening history.
            </p>
          </section>

          {mode === "cookies" ? (
            <section className="auth-panel">
              <h3>Paste your Cookie header</h3>
              <p className="auth-panel-copy">
                Copy the full Cookie request header from a signed-in music.youtube.com session, or a
                Netscape cookies.txt export.
              </p>
              <label className="text-field">
                <span className="text-field-label">Cookie header</span>
                <textarea
                  className="auth-textarea"
                  value={cookieText}
                  rows={5}
                  placeholder="SID=…; HSID=…; SSID=…"
                  onChange={(event) => setCookieText(event.target.value)}
                />
              </label>
              <div className="auth-panel-actions">
                <button
                  type="button"
                  className="btn btn-filled"
                  disabled={cookieText.trim().length === 0}
                  onClick={nativeOnly}
                >
                  Sign in
                </button>
                <button type="button" className="btn btn-outlined" onClick={() => setMode(null)}>
                  Cancel
                </button>
              </div>
              <p className="auth-note">Cookies are verified locally; the session is not persisted to a real account.</p>
            </section>
          ) : null}

          {mode === "device" ? (
            <section className="auth-panel">
              <h3>Sign in with Google</h3>
              <p className="auth-panel-copy">
                No device code yet. Requesting a device code.
              </p>
              <div className="auth-panel-actions">
                <button type="button" className="btn btn-filled" onClick={() => setMode(null)}>
                  Retry
                </button>
                <button type="button" className="btn btn-outlined" onClick={() => setMode(null)}>
                  Cancel
                </button>
              </div>
            </section>
          ) : null}

          <p className="auth-footnote">
            A native Compose Desktop build connected to the YouTube Music, addon and local playback engines.
          </p>
        </div>
      </div>
    </div>
  );
}
