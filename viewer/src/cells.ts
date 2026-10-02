import type { CellRef } from "./api";

export type Choice = { target: string; variant?: string; state?: string; breakpoint: string; theme: string };

export type Options = {
  targets: string[];
  variants: string[];
  states: string[];
  breakpoints: string[];
  themes: string[];
};

/** `screen:<name>` or `component:<name>`. */
export const targetOf = (cell: CellRef) => (cell.screen ? `screen:${cell.screen}` : `component:${cell.component}`);

const distinct = (values: (string | undefined)[]) =>
  [...new Set(values)].filter((v): v is string => v !== undefined);

/** Every screen the spec renders, in the order its cells first appear. */
export const screens = (cells: CellRef[]) => distinct(cells.map((c) => c.screen));

/** What can be chosen for `target` among the cells the spec renders. */
export function options(cells: CellRef[], target: string): Options {
  const mine = cells.filter((c) => targetOf(c) === target);
  return {
    targets: distinct(cells.map(targetOf)),
    variants: distinct(mine.map((c) => c.variant)),
    states: distinct(mine.map((c) => c.state)),
    breakpoints: distinct(mine.map((c) => c.breakpoint)),
    themes: distinct(mine.map((c) => c.theme)),
  };
}

/** The matrix cell closest to `wanted`: each field kept when the cell exists, else the first available, screens first. */
export function choose(cells: CellRef[], wanted: Partial<Choice>): CellRef | undefined {
  const screens = cells.filter((c) => c.screen);
  let rest = screens.length && !cells.some((c) => targetOf(c) === wanted.target) ? screens : cells;
  const narrow = (pick: (c: CellRef) => string | undefined, want: string | undefined) => {
    const matching = rest.filter((c) => pick(c) === want);
    rest = matching.length ? matching : rest.filter((c) => pick(c) === pick(rest[0]));
  };
  narrow(targetOf, wanted.target);
  narrow((c) => c.variant, wanted.variant);
  narrow((c) => c.state, wanted.state);
  narrow((c) => c.breakpoint, wanted.breakpoint);
  narrow((c) => c.theme, wanted.theme);
  return rest[0];
}
