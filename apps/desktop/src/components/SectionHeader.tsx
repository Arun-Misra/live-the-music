import { Icon, type IconName } from "./Icon";
import { MenuButton, type MenuItem } from "./Menu";
import "./SectionHeader.css";

export type SectionMenu = {
  pinned?: boolean;
  onTogglePin?: () => void;
  onHide?: () => void;
  extra?: MenuItem[];
};

export type SectionHeaderProps = {
  title: string;
  subtitle?: string;
  actionText?: string;
  actionIcon?: IconName;
  onAction?: () => void;
  onShuffle?: () => void;
  menu?: SectionMenu;
  className?: string;
};

/**
 * Port of `FeedSectionHeaderV2Port`: bold shelf title, quiet subtitle, circular
 * shuffle, tonal action pill and the desktop-only overflow menu.
 */
export function SectionHeader({
  title,
  subtitle,
  actionText,
  actionIcon,
  onAction,
  onShuffle,
  menu,
  className,
}: SectionHeaderProps) {
  const showAction = Boolean(actionText && onAction && actionText !== "Play all");
  const menuItems: MenuItem[] = [];
  if (menu?.onTogglePin) {
    menuItems.push({
      id: "pin",
      label: menu.pinned ? "Unpin from top" : "Pin at the top",
      icon: "push-pin",
      onSelect: menu.onTogglePin,
    });
  }
  if (menu?.onHide) {
    menuItems.push({
      id: "hide",
      label: "Hide section",
      icon: "visibility-off",
      onSelect: menu.onHide,
    });
  }
  menu?.extra?.forEach((item) => menuItems.push(item));

  const classes = ["section-header"];
  if (className) classes.push(className);

  return (
    <div className={classes.join(" ")}>
      <div className="section-heading">
        <h2 className="section-title">{title}</h2>
        {subtitle ? <p className="section-subtitle">{subtitle}</p> : null}
      </div>
      {onShuffle ? (
        <button
          type="button"
          className="section-shuffle"
          aria-label={`Shuffle ${title}`}
          onClick={onShuffle}
        >
          <Icon name="shuffle" size={18} filled />
        </button>
      ) : null}
      {showAction ? (
        <button type="button" className="section-action" onClick={onAction}>
          {actionIcon ? <Icon name={actionIcon} size={15} /> : null}
          <span>{actionText}</span>
        </button>
      ) : null}
      {menuItems.length > 0 ? <MenuButton items={menuItems} size="small" className="section-menu" /> : null}
    </div>
  );
}
