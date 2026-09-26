/** Converts inclusive local calendar days into an explicit-offset UTC half-open range. */
export function localDayRange(from: string, to: string): { after?: string; before?: string } {
  const parse = (value: string) => {
    const match = /^(\d{4})-(\d{2})-(\d{2})$/u.exec(value);
    if (!match) return null;
    return new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]));
  };
  const start = from ? parse(from) : null;
  const end = to ? parse(to) : null;
  const range: { after?: string; before?: string } = {};
  if (start) range.after = start.toISOString();
  if (end) {
    // Local midnight of the following day keeps DST-shortened or -lengthened days whole.
    end.setDate(end.getDate() + 1);
    range.before = end.toISOString();
  }
  return range;
}

export function timeZoneLabel(now = new Date()): string {
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone || "local time";
  const minutes = -now.getTimezoneOffset();
  const sign = minutes >= 0 ? "+" : "−";
  const absolute = Math.abs(minutes);
  const offset = `UTC${sign}${String(Math.floor(absolute / 60)).padStart(2, "0")}:${String(absolute % 60).padStart(2, "0")}`;
  return `${zone} (${offset})`;
}
