import ts from "typescript";

/**
 * Letters are shortcuts with a name in the manifest, so that the user can change them and they work on every keyboard
 * (`page.onShortcut`, docs/plugins.md "Shortcuts"). A page listens to `keydown` only for what depends on the focus: Enter, Escape,
 * Tab, Space and the arrows. This finds what asks an event for a letter: a comparison, a `case`, a list or a table that it is
 * looked up in, also by its name in the same file, and the name of a letter's key (`"KeyF"`) wherever it stands. It does not see a
 * key that was put into a variable of another name, a regular expression, a function that compares, or a table of another file.
 */
const isLetter = (text: string) => /^\p{L}$/u.test(text);
const isLetterKey = (text: string) => /^Key[A-Z]$/.test(text);

/** `event.key`, `event.code`, both taken out of it, and in upper or lower case. */
function isPressed(node: ts.Expression): boolean {
  if (ts.isParenthesizedExpression(node)) return isPressed(node.expression);
  if (ts.isIdentifier(node)) return node.text === "key" || node.text === "code";
  if (ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression))
    return (
      /^to(Locale)?(Lower|Upper)Case$/.test(node.expression.name.text) &&
      isPressed(node.expression.expression)
    );
  return ts.isPropertyAccessExpression(node) && (node.name.text === "key" || node.name.text === "code");
}

const isLetterText = (node: ts.Node) => ts.isStringLiteralLike(node) && isLetter(node.text);

/** The code of a letter's key in the old `keyCode`, beside which it stands. */
const isLetterCode = (pressed: ts.Expression, node: ts.Node) =>
  ts.isPropertyAccessExpression(pressed) &&
  pressed.name.text === "keyCode" &&
  ts.isNumericLiteral(node) &&
  /^[A-Z]$/.test(String.fromCharCode(Number(node.text)));

const isOneLetter = (pressed: ts.Expression, node: ts.Node) =>
  (isPressed(pressed) && isLetterText(node)) || isLetterCode(pressed, node);

const EQUALITY = new Set([
  ts.SyntaxKind.EqualsEqualsEqualsToken,
  ts.SyntaxKind.ExclamationEqualsEqualsToken,
  ts.SyntaxKind.EqualsEqualsToken,
  ts.SyntaxKind.ExclamationEqualsToken,
]);

/** `["f", find]` of a `Map`. */
function isEntryOfLetter(node: ts.Node): boolean {
  const [key] = ts.isArrayLiteralExpression(node) ? node.elements : [];
  return key !== undefined && isLetterText(key);
}

/** The lists and tables of a file by the names they are given. */
function tablesOf(file: ts.SourceFile): Map<string, ts.Expression[]> {
  const tables = new Map<string, ts.Expression[]>();
  const visit = (node: ts.Node): void => {
    if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name) && node.initializer !== undefined)
      tables.set(node.name.text, [...(tables.get(node.name.text) ?? []), node.initializer]);
    ts.forEachChild(node, visit);
  };
  visit(file);
  return tables;
}

/** Whether some letter stands in what the key is looked up in. */
function holdsLetter(node: ts.Expression): boolean {
  if (!ts.isIdentifier(node)) return writesLetter(node);
  return tablesOf(node.getSourceFile()).get(node.text)?.some(writesLetter) ?? false;
}

function writesLetter(node: ts.Expression): boolean {
  if (ts.isParenthesizedExpression(node) || ts.isAsExpression(node)) return writesLetter(node.expression);
  if (ts.isArrayLiteralExpression(node))
    return node.elements.some((one) => isLetterText(one) || isEntryOfLetter(one));
  if (ts.isNewExpression(node)) return node.arguments?.some(writesLetter) ?? false;
  if (ts.isStringLiteralLike(node)) return /\p{L}/u.test(node.text);
  if (!ts.isObjectLiteralExpression(node)) return false;
  return node.properties.some(
    ({ name }) =>
      name !== undefined && (ts.isIdentifier(name) || ts.isStringLiteral(name)) && isLetter(name.text),
  );
}

function asksForLetter(node: ts.Node): boolean {
  if (ts.isStringLiteralLike(node) || (ts.isIdentifier(node) && ts.isPropertyAssignment(node.parent)))
    return isLetterKey(node.text);
  if (ts.isBinaryExpression(node) && EQUALITY.has(node.operatorToken.kind))
    return isOneLetter(node.left, node.right) || isOneLetter(node.right, node.left);
  if (ts.isCaseClause(node)) return isOneLetter(node.parent.parent.expression, node.expression);
  if (ts.isElementAccessExpression(node))
    return isPressed(node.argumentExpression) && holdsLetter(node.expression);
  if (ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression)) {
    const [asked] = node.arguments;
    const isLookup = ["includes", "has", "indexOf", "get"].includes(node.expression.name.text);
    return isLookup && asked !== undefined && isPressed(asked) && holdsLetter(node.expression.expression);
  }
  return false;
}

/** The lines of a source that ask a pressed key for a letter, as `<line>: <code>`. */
export function letterKeys(file: string, source: string): string[] {
  const parsed = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
  const found: string[] = [];
  const visit = (node: ts.Node): void => {
    if (asksForLetter(node)) {
      const { line } = parsed.getLineAndCharacterOfPosition(node.getStart(parsed));
      found.push(`${line + 1}: ${node.getText(parsed).split("\n")[0]}`);
    }
    ts.forEachChild(node, visit);
  };
  visit(parsed);
  return found;
}
