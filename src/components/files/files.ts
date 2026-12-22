import {
  BookOpenIcon,
  ChartColumnIcon,
  DatabaseIcon,
  FileCodeIcon,
  FileIcon,
  FileTextIcon,
  ImageIcon,
  LibraryIcon,
  LightbulbIcon,
  Table2Icon,
  type LucideIcon,
} from "lucide-react";

/** The groups the Files screen's tabs filter by. */
export type FileKind = "data" | "document" | "image" | "script" | "other";

const DATA = /\.(csv|tsv|xlsx?|json|parquet|feather|sav|dta|rds)$/i;
const SCRIPT = /\.(py|r|sh|js|ts|sql|jl|m)$/i;
const DOCUMENT = /\.(pdf|docx?|odt|rtf|md|txt|pptx?)$/i;

/** Whether `name` is a document, which opens in the document view rather than another app. */
export const isDocument = (name: string) => name.toLowerCase().endsWith(".qmd");

/** An Asset's kind: by name for scripts, else by media type, or name when the type is generic. */
export function fileKind(mediaType: string, name: string): FileKind {
  if (SCRIPT.test(name)) return "script";
  if (mediaType.startsWith("image/")) return "image";
  if (DATA.test(name) || /csv|spreadsheet|excel|json|parquet/.test(mediaType)) return "data";
  if (DOCUMENT.test(name) || /pdf|word|markdown|text\/plain|presentation/.test(mediaType)) {
    return "document";
  }
  return "other";
}

const FILE_ICONS: Record<FileKind, LucideIcon> = {
  data: Table2Icon,
  document: FileTextIcon,
  image: ImageIcon,
  script: FileCodeIcon,
  other: FileIcon,
};

export const fileIcon = (mediaType: string, name: string) => FILE_ICONS[fileKind(mediaType, name)];

const OUTPUT_ICONS: Record<string, LucideIcon> = {
  chart: ChartColumnIcon,
  table: Table2Icon,
  image: ImageIcon,
  "paper-sources": BookOpenIcon,
  theories: LightbulbIcon,
  "dataset-results": DatabaseIcon,
  "library-documents": LibraryIcon,
};

export const outputIcon = (kind: string) => OUTPUT_ICONS[kind] ?? FileIcon;
