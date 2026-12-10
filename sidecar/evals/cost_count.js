// promptfoo shows what a JavaScript hook prints, but not what a Python hook prints.
const MODEL_GRADED = /^(llm-rubric|model-graded-|g-eval|factuality|answer-relevance|context-)/;

export async function costCount(hookName, context) {
  if (hookName !== 'beforeAll') return;
  const { tests = [], providers = [], defaultTest = {} } = context.suite;
  const graded = (test) =>
    [...(defaultTest.assert || []), ...(test.assert || [])].filter((a) => MODEL_GRADED.test(a.type))
      .length;
  const runs = tests.length * providers.length;
  const grades = tests.reduce((sum, test) => sum + graded(test), 0) * providers.length;
  const count = (n, word) => `${n} ${word}${n === 1 ? '' : 's'}`;
  console.log(
    `This evaluation makes ${count(runs, 'run')} and ${count(grades, 'graded answer')}, ` +
      'billed to the Anthropic key in ANTHROPIC_API_KEY.',
  );
}
