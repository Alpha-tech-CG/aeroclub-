/**
 * Icônes Solar (fichiers SVG locaux dans /public/icons, aucune dépendance réseau :
 * important en 3G/4G). Rendu par masque CSS : l'icône prend la couleur du texte.
 */
export type IconName =
  | "arrow-right-linear"
  | "bell-bold"
  | "book-2-bold"
  | "book-bookmark-bold"
  | "calendar-add-bold"
  | "calendar-bold"
  | "card-send-bold"
  | "chart-square-bold"
  | "check-circle-bold"
  | "clock-circle-bold"
  | "cloud-sun-bold"
  | "compass-bold"
  | "danger-triangle-bold"
  | "diploma-verified-bold"
  | "headphones-round-sound-bold"
  | "history-bold"
  | "lock-keyhole-bold"
  | "home-2-bold"
  | "magic-stick-3-bold"
  | "microphone-3-bold"
  | "pen-bold"
  | "plain-2-bold"
  | "plain-bold"
  | "play-circle-bold"
  | "radar-bold"
  | "stop-circle-bold"
  | "user-speak-bold"
  | "users-group-rounded-bold"
  | "volume-loud-bold"
  | "wind-bold";

export default function Icon({ name, size = 16, className = "" }: { name: IconName; size?: number; className?: string }) {
  const url = `url(/icons/solar-${name}.svg)`;
  return (
    <span
      aria-hidden
      className={`inline-block shrink-0 bg-current ${className}`}
      style={{ width: size, height: size, maskImage: url, WebkitMaskImage: url, maskSize: "contain", WebkitMaskSize: "contain", maskRepeat: "no-repeat", WebkitMaskRepeat: "no-repeat" }}
    />
  );
}
