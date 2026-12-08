import {
  Archive, Bell, Bike, Book, Bookmark, Brain, Briefcase, Brush, Building2, Cake, Calendar, Camera, Car, ChartColumn, Clock, Cloud,
  Code, Coffee, Cpu, CreditCard, Database, Droplet, Dumbbell, Eye, FileText, Film, Flag, Flame, Folder, Gamepad2, Gift, Globe,
  GraduationCap, Hammer, Headphones, Heart, House, Image as ImageIcon, Key, Laptop, Layers, LayoutGrid, Leaf, Library, Lightbulb, Link as LinkIcon, Lock,
  Mail, Map as MapIcon, MessageSquare, Mic, Monitor, Moon, Mountain, Music, Network, Package, Paintbrush, Palette, PawPrint, Pen, Pencil,
  Phone, Plane, Puzzle, Rocket, Server, Settings, Shapes, Shield, ShoppingCart, Smartphone, Smile, Snowflake, Sparkles, Star, Sun,
  Tag, TagIcon, Target, Terminal, ThumbsUp, Trophy, Tv, Type as TypeIcon, User, Users, Utensils, WandSparkles, Wifi, Wrench, Zap,
  type LucideIcon,
} from "lucide-react";
import { iconUrl, type Icon } from "../api";
import { tagColor } from "../library";

// Symbole d'un tag (champ `symbol` de Tag en Rust) : `emoji:🎨`, `lucide:<Nom>` ou `icon:<id>` (une icône
// de la bibliothèque). Vide, ou icône disparue : l'étiquette à la couleur du tag, comme avant.

/** Symboles proposés (Lucide, déjà utilisé par l'interface) */
export const SYMBOLS: [string, LucideIcon][] = Object.entries({
  Star, Heart, Sparkles, Zap, Flame, Rocket, Target, Flag, Trophy, Lightbulb, Palette, Paintbrush, Brush, Pen, Pencil, Type: TypeIcon, Shapes,
  Layers, LayoutGrid, Image: ImageIcon, Camera, Film, Tv, Music, Headphones, Mic, Gamepad2, Puzzle, Book, Library, Bookmark, FileText,
  Folder, Archive, Package, Gift, ShoppingCart, CreditCard, Briefcase, Building2, House, Car, Bike, Plane, Map: MapIcon, Globe, Mountain,
  Leaf, PawPrint, Sun, Moon, Cloud, Snowflake, Droplet, Code, Terminal, Database, Server, Network, Cpu, Monitor, Laptop,
  Smartphone, Wifi, Link: LinkIcon, Lock, Key, Shield, Settings, Wrench, Hammer, WandSparkles, Bell, Calendar, Clock, Mail, MessageSquare,
  Phone, User, Users, Smile, ThumbsUp, Eye, Brain, GraduationCap, Coffee, Utensils, Cake, Dumbbell, ChartColumn, Tag,
}) as [string, LucideIcon][];

const BY_NAME = new Map(SYMBOLS);

/** Emoji proposés ; n'importe quel autre se tape dans le champ du sélecteur */
export const EMOJIS = [
  "⭐️", "❤️", "🔥", "✨", "⚡️", "🎯", "🚀", "💡", "🎨", "🖌️", "✏️", "📐", "🧩", "🎲", "🎮", "🎬",
  "📷", "🎵", "🎧", "📚", "📌", "📎", "🗂️", "📁", "🏷️", "🔖", "✅", "⚠️", "❓", "🔒", "🔑", "🛠️",
  "⚙️", "🧪", "💻", "🖥️", "📱", "⌚️", "🌐", "📡", "🔌", "🏠", "🏢", "🚗", "✈️", "🗺️", "🧭", "⛰️",
  "🌳", "🌱", "🌸", "☀️", "🌙", "❄️", "🌊", "🐶", "🐱", "🦊", "🐝", "🦋", "🍎", "☕️", "🍕", "🎁",
  "🎉", "💼", "💰", "📈", "📊", "✉️", "💬", "👥", "👤", "😀", "👍", "🧠", "🎓", "🏆", "🥇", "🩺",
];

export const emojiOf = (symbol?: string) => (symbol?.startsWith("emoji:") ? symbol.slice(6) : null);
export const lucideOf = (symbol?: string) => (symbol?.startsWith("lucide:") ? (BY_NAME.get(symbol.slice(7)) ?? null) : null);
export const iconIdOf = (symbol?: string) => (symbol?.startsWith("icon:") ? symbol.slice(5) : null);

interface Props {
  symbol?: string;
  color: string;
  /** Icônes de la bibliothèque, pour un symbole `icon:<id>` */
  icons?: Map<string, Icon>;
  size?: number;
}

/** Symbole d'un tag dans la barre latérale, les menus et l'inspecteur. */
export default function TagSymbol({ symbol, color, icons, size = 15 }: Props) {
  const emoji = emojiOf(symbol);
  if (emoji) return <span style={{ fontSize: size - 1, lineHeight: 1, width: size, textAlign: "center" }}>{emoji}</span>;
  const Lucide = lucideOf(symbol);
  if (Lucide) return <Lucide size={size} strokeWidth={1.75} style={{ color: tagColor(color) }} />;
  const icon = iconIdOf(symbol) ? icons?.get(iconIdOf(symbol)!) : undefined;
  if (icon) {
    const src = icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, 64);
    return <img src={src} alt="" draggable={false} style={{ width: size, height: size, objectFit: "contain" }} />;
  }
  return <TagIcon size={size} strokeWidth={1.75} style={{ color: tagColor(color) }} fill={tagColor(color)} fillOpacity={0.25} />;
}
