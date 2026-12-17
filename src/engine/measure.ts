// 浏览器量字接口，排版与度量缓存由 NotaCore 管理。
import { Rect } from "./geom";

export interface TextMetrics {
  width: number;
  /** tight bounding box of the rendered text, baseline at y=0 */
  bbox: Rect;
}

export type FontStyle = "normal" | "italic";
export type FontWeight = "normal" | "bold";
export type FeatureList = readonly string[];

/** 测量后端：只管「这串字在这个字体下多宽、墨在哪」，不缓存（缓存在本文件）。 */
export interface MeasureBackend {
  /** 一串字的 advance 与墨迹盒（相对落笔点，基线 y = 0，向下为正）。`features` 开 OpenType 特性（`chws`/`halt`）。 */
  glyph(text: string, family: string, size: number, weight: FontWeight, features: FeatureList | undefined, style: FontStyle): TextMetrics;
  /** 开着 `features` 排这串字的逐**码点**落笔点与总宽（shaping/GPOS 之后）。 */
  positions(text: string, family: string, size: number, weight: FontWeight, features: FeatureList): { xs: number[]; width: number };
  /** 字体全局 ascent（负，基线以上）/ descent（正）。 */
  fontMetrics(family: string, size: number, weight: FontWeight, style: FontStyle): { ascent: number; descent: number };
  /** SVG path `d` 的紧包围盒。 */
  pathBounds(d: string): Rect;
}

export function featureSettings(features?: FeatureList): string {
  if (!features || !features.length) return "";
  return features.map((f) => `"${f}" 1`).join(", ");
}
