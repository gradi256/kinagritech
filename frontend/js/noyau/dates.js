// Dates serveur : "YYYY-MM-DD HH:MM:SS" (UTC, écrit par SQLite) ou RFC 3339.

export function parseServerDate(value) {
  if (!value) return null;
  const text = String(value);
  const normalized = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}(:\d{2}(\.\d+)?)?$/.test(text) ? `${text.replace(" ", "T")}Z` : text;
  const date = new Date(normalized);
  return Number.isNaN(date.getTime()) ? null : date;
}

export const formatDateTime = value => parseServerDate(value)?.toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" }) ?? "—";
export const formatDate = value => parseServerDate(value)?.toLocaleDateString("fr-FR") ?? "—";
