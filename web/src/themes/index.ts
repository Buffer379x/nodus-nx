/** Themes und Farbschemata. Ein neues Theme ist ein Ordner in themes/, ein neues Schema zwei Dateien in schemes/. */
export interface Theme {
  id: string;
  name: string;
  text: string;
  order: number;
  /** Darstellung der Herkunft: Kürzel URIM oder Strang. */
  sources: 'mask' | 'strand';
}

export interface Scheme {
  id: string;
  name: string;
  text: string;
  order: number;
}

import.meta.glob(['./*/theme.css', '../schemes/*.css'], { eager: true });
const byOrder = (a: { order: number }, b: { order: number }) => a.order - b.order;
export const THEMES = Object.values(import.meta.glob<Theme>('./*/theme.ts', { eager: true, import: 'default' })).sort(byOrder);
export const SCHEMES = Object.values(import.meta.glob<Scheme>('../schemes/*.ts', { eager: true, import: 'default' })).sort(byOrder);

/** Unbekanntes (etwa ein entferntes Theme) fällt auf den Standard zurück. */
export const themeOf = (id?: string | null) => THEMES.find((t) => t.id === id) ?? THEMES[0];
export const schemeOf = (id?: string | null) => SCHEMES.find((s) => s.id === id) ?? SCHEMES[0];
