import { useEffect, useState } from "react";
import "./GreetingHeader.css";

const greetingFor = (hour: number): string => {
  if (hour >= 5 && hour <= 11) return "Good morning";
  if (hour >= 12 && hour <= 16) return "Good afternoon";
  if (hour >= 17 && hour <= 21) return "Good evening";
  return "Good night";
};

const formatDate = (): string => {
  try {
    return new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric" })
      .format(new Date())
      .toUpperCase();
  } catch {
    return "";
  }
};

export type GreetingHeaderProps = {
  name?: string;
  className?: string;
};

/** Time-of-day greeting + uppercase date — port of `HomeGreetingHeaderPort`. */
export function GreetingHeader({ name, className }: GreetingHeaderProps) {
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 60_000);
    return () => window.clearInterval(timer);
  }, []);

  const greeting = greetingFor(now.getHours());
  const first = name?.trim().split(/\s+/)[0];
  const classes = ["greeting-header"];
  if (className) classes.push(className);

  return (
    <div className={classes.join(" ")}>
      <h2 className="greeting-title">{first ? `${greeting}, ${first}` : greeting}</h2>
      <p className="greeting-date">{formatDate()}</p>
    </div>
  );
}
