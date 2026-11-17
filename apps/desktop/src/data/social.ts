/**
 * Preview social graph. The Compose Friends screen builds these rows inline;
 * this build keeps the same illustrative data in one place so the friend
 * profile route can read it too. Accounts and social sync are not connected.
 */

export type FriendActivity = {
  title: string;
  subtitle: string;
};

export type Friend = {
  id: string;
  name: string;
  status: string;
  following?: boolean;
  seed: string;
  listeningNow: FriendActivity;
  recentlyPlayed: FriendActivity[];
};

export const friends: Friend[] = [
  {
    id: "f1",
    name: "Maya",
    status: "Listening to Men I Trust",
    following: true,
    seed: "friend-maya",
    listeningNow: { title: "Show Me How", subtitle: "Men I Trust · Oncle Jazz" },
    recentlyPlayed: [
      { title: "Tailwhip", subtitle: "Men I Trust · Yesterday" },
      { title: "Numb", subtitle: "Men I Trust · Monday" },
    ],
  },
  {
    id: "f2",
    name: "Rohan",
    status: "Recently played ODESZA",
    seed: "friend-rohan",
    listeningNow: { title: "A Moment Apart", subtitle: "ODESZA · A Moment Apart" },
    recentlyPlayed: [
      { title: "Line of Sight", subtitle: "ODESZA · Yesterday" },
      { title: "Loyal", subtitle: "ODESZA · Monday" },
    ],
  },
  {
    id: "f3",
    name: "Aarav",
    status: "Exploring indie electronic",
    seed: "friend-aarav",
    listeningNow: { title: "Low Signal", subtitle: "Kestrel & Kite · Night Bus" },
    recentlyPlayed: [
      { title: "Fever Map", subtitle: "Kestrel & Kite · Yesterday" },
      { title: "Undertow", subtitle: "Kestrel & Kite · Monday" },
    ],
  },
  {
    id: "f4",
    name: "Isha",
    status: "Listening to Khruangbin",
    following: true,
    seed: "friend-isha",
    listeningNow: { title: "Time (You and I)", subtitle: "Khruangbin · Mordechai" },
    recentlyPlayed: [
      { title: "Texas Sun", subtitle: "Khruangbin · Yesterday" },
      { title: "August 10", subtitle: "Khruangbin · Monday" },
    ],
  },
];

export function friendById(id: string): Friend | undefined {
  return friends.find((friend) => friend.id === id);
}

export function friendByName(name: string): Friend | undefined {
  return friends.find((friend) => friend.name === name);
}

/** Friends that follow the listener back in the preview snapshot. */
export const defaultFollowing = ["Maya", "Isha"];
