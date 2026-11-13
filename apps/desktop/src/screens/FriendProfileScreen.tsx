import { useState } from "react";
import { Artwork } from "../components/Artwork";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { defaultFollowing, friendById } from "../data/social";
import { useUi } from "../state/ui";
import "./FriendProfileScreen.css";

/**
 * Friend profile — port of `FriendProfilePortScreen`: the centred identity hero
 * with avatar, name and status, the follow action and the recently played list.
 *
 * Accounts and social sync are not connected; follow state is local preview
 * state, exactly like the Compose friend dialog.
 */
export function FriendProfileScreen({ friendId, onBack }: { friendId: string; onBack: () => void }) {
  const { toast } = useUi();
  const friend = friendById(friendId);
  const [following, setFollowing] = useState(() =>
    friend ? defaultFollowing.includes(friend.name) : false,
  );

  if (!friend) {
    return (
      <div className="friend-profile-screen">
        <ExpressiveHeader title="Profile" onBack={onBack} />
        <EmptyState
          fill
          icon="person"
          title="Profile not found"
          body="This friend is not part of the preview social graph."
        />
      </div>
    );
  }

  const recent = [friend.listeningNow, ...friend.recentlyPlayed];

  return (
    <div className="friend-profile-screen">
      <div className="friend-profile-inner">
        <ExpressiveHeader
          title={friend.name}
          subtitle={`@${friend.name.toLowerCase()}`}
          onBack={onBack}
        />

        <div className="friend-profile-scroll">
          <section className="friend-profile-hero">
            <span className="friend-profile-avatar" aria-hidden="true">
              <Artwork seed={friend.seed} radius="50%" icon="person" style={{ width: 96, height: 96 }} />
            </span>
            <h2>{friend.name}</h2>
            <p className="friend-profile-status">{friend.status}</p>
            <button
              type="button"
              className={following ? "btn btn-tonal friend-profile-follow" : "btn btn-filled friend-profile-follow"}
              onClick={() => {
                const next = !following;
                setFollowing(next);
                toast(next ? `Following ${friend.name}` : `Unfollowed ${friend.name}`);
              }}
            >
              <Icon name={following ? "check" : "person-add"} size={18} />
              {following ? "Following" : `Follow ${friend.name}`}
            </button>
          </section>

          <h3 className="friend-profile-heading">Recently played</h3>

          <div className="friend-profile-rows">
            {recent.map((entry, index) => (
              <div
                className="friend-profile-row"
                key={`${entry.title}-${index}`}
                title="Preview activity"
              >
                <Artwork
                  seed={`friend-track-${friend.id}-${index}`}
                  radius="12px"
                  style={{ width: 52, height: 52, flex: "none" }}
                />
                <span className="friend-profile-row-text">
                  <span className="friend-profile-row-title truncate">{entry.title}</span>
                  <span className="friend-profile-row-sub truncate">{entry.subtitle}</span>
                </span>
                {index === 0 ? <span className="friend-profile-live">Listening now</span> : null}
              </div>
            ))}
          </div>

          <p className="friend-profile-footnote">
            Profile and follow state are local previews; no social account is connected.
          </p>
        </div>
      </div>
    </div>
  );
}
