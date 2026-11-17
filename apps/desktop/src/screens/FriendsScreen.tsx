import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { GroupRow, groupPositionFor } from "../components/GroupRow";
import { Icon } from "../components/Icon";
import { friends } from "../data/social";
import { useNavigation } from "../state/navigation";
import "./FriendsScreen.css";

/**
 * Friends — port of `FriendsPortScreen`: the listening-together hero, a Jam
 * row and the recently active friend list. Friend rows push the profile route,
 * which owns the follow action.
 *
 * Activity is illustrative preview data; accounts and social sync are not
 * connected in this build.
 */
export function FriendsScreen() {
  const { pop, push } = useNavigation();

  return (
    <div className="friends-screen">
      <div className="friends-inner">
        <ExpressiveHeader
          title="Friends"
          subtitle="Long-press a friend to pin"
          onBack={pop}
        />

        <div className="friends-scroll">
          <button type="button" className="friends-hero" onClick={() => push("jam")}>
            <Icon name="queue-music" size={25} filled />
            <span className="friends-hero-text">
              <span className="friends-hero-title">Listening together</span>
              <span className="friends-hero-sub">Share discoveries and compare your sound</span>
            </span>
          </button>

          <GroupRow
            icon="graphic-eq"
            title="Start a Jam"
            subtitle="Listen together in real time"
            onClick={() => push("jam")}
          />

          <h2 className="friends-heading">Recently active</h2>

          <div className="friends-list">
            {friends.map((friend, index) => (
              <GroupRow
                key={friend.id}
                icon="graphic-eq"
                title={friend.name}
                subtitle={friend.following ? `${friend.status} · Following` : friend.status}
                position={groupPositionFor(index, friends.length)}
                onClick={() => push("friend", { id: friend.id })}
              />
            ))}
          </div>

          <p className="friends-footnote">
            Friend activity is illustrative preview data. Accounts and social sync are not connected.
          </p>
        </div>
      </div>
    </div>
  );
}
