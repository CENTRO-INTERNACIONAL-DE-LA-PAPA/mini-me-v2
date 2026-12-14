import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const FOLDERS = [
  "src",
  "scripts",
  "src-tauri/src",
  "src-tauri/runner",
  "sidecar/src",
  "sidecar/tests",
  "sidecar/evals",
];
const SKIPPED_FOLDERS = ["src/components/ui/"];
const EXTENSIONS = [".rs", ".py", ".ts", ".tsx", ".js", ".mjs", ".css"];

const MIDDLE_DOT = "·";
const DIVIDER = /([-=*#~_])\1{3,}/;
const COMMENT_START = {
  ".rs": /^\s*\/\//,
  ".py": /^\s*#/,
  default: /^\s*(\/\/|\/\*|\*)/,
};
const SKIPPED_TEST = {
  ".rs": /#\[ignore\b/,
  ".py": /pytest\.(mark\.skip(if)?\b|skip\()/,
  default: /\b(it|test|describe)\.(skip|todo)\b/,
};

function checkedFiles() {
  const listed = execFileSync("git", ["ls-files", "--", ...FOLDERS], { encoding: "utf8" });
  return listed
    .split("\n")
    .filter((file) => EXTENSIONS.some((extension) => file.endsWith(extension)))
    .filter((file) => !SKIPPED_FOLDERS.some((folder) => file.startsWith(folder)));
}

function rulesFor(file) {
  const extension = file.slice(file.lastIndexOf("."));
  return {
    comment: COMMENT_START[extension] ?? COMMENT_START.default,
    skippedTest: SKIPPED_TEST[extension] ?? SKIPPED_TEST.default,
  };
}

function problemsIn(file) {
  const { comment, skippedTest } = rulesFor(file);
  const problems = [];
  readFileSync(file, "utf8")
    .split("\n")
    .forEach((line, index) => {
      const at = `${file}:${index + 1}`;
      if (comment.test(line) && DIVIDER.test(line)) problems.push(`${at}: divider comment`);
      if (line.includes(MIDDLE_DOT)) problems.push(`${at}: "${MIDDLE_DOT}" separator`);
      if (skippedTest.test(line)) problems.push(`${at}: skipped test`);
    });
  return problems;
}

const problems = checkedFiles().flatMap(problemsIn);
for (const problem of problems) console.log(problem);
if (problems.length > 0) {
  console.log(`\n${problems.length} convention problem(s); see CLAUDE.md.`);
  process.exit(1);
}
