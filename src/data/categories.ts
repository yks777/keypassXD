export const UNCATEGORIZED = "";
export const UNCATEGORIZED_LABEL = "Uncategorized";

export const categoryLabel = (category: string): string => category.trim() || UNCATEGORIZED_LABEL;

export const normalizeCategory = (value: string): string => value.trim();

export const isReservedCategory = (value: string): boolean =>
  value.trim().toLowerCase() === UNCATEGORIZED_LABEL.toLowerCase();

export const uniqueCategories = (categories: Iterable<string>): string[] =>
  Array.from(new Set(Array.from(categories).map((category) => category.trim()).filter(Boolean))).sort((a, b) =>
    a.localeCompare(b),
  );
