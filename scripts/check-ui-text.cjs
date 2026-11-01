const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const ts = require('typescript')

const untranslated = []
function walk(directory) {
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    if (entry.name === '__tests__') continue
    const file = path.join(directory, entry.name)
    if (entry.isDirectory()) { walk(file); continue }
    if (!file.endsWith('.tsx')) continue
    const root = ts.createSourceFile(file, fs.readFileSync(file, 'utf8'), ts.ScriptTarget.Latest, true)
    function visit(node) {
      let text = ts.isJsxText(node) ? node.text.trim() : ''
      if (ts.isJsxAttribute(node) && ['aria-label', 'placeholder', 'title', 'alt'].includes(node.name.text)) {
        if (node.initializer && ts.isStringLiteral(node.initializer)) text = node.initializer.text
        const expression = node.initializer?.expression
        if (expression && ts.isTemplateExpression(expression)) text = expression.head.text
      }
      if (/[A-Za-z]{3}/.test(text) && text !== 'OpenTypeless') {
        untranslated.push(`${file}:${root.getLineAndCharacterOfPosition(node.pos).line + 1} ${text}`)
      }
      ts.forEachChild(node, visit)
    }
    visit(root)
  }
}
walk('src')
assert.deepEqual(untranslated, [], `Untranslated visible JSX text:\n${untranslated.join('\n')}`)
console.log('Visible JSX text and accessibility labels checked.')
