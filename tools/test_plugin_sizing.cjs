// Run with node --test tools/test_plugin_sizing.cjs. Load the QML script unchanged.
const { test } = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const vm = require('node:vm')
const file = path.join(__dirname, '../packaging/linux/vandrare.omarke/Sizing.js')
const resolve = vm.runInNewContext(fs.readFileSync(file, 'utf8') + '\nresolve')

function check(name, settings, expected) {
    test(name, () => assert.deepEqual({ ...resolve(settings, 18) }, expected))
}

check('defaults', {}, { header: 19, sidebar: 14, footer: 15, icon: 16, toolbar: 22 })
check('automatic sizes at 125%', { global_size: 16, ui_scale: 125 },
    { header: 26, sidebar: 20, footer: 21, icon: 20, toolbar: 28 })
check('shell font and large toolbar', { follow_shell_font: true, ui_scale: 150, toolbar_pct: 125 },
    { header: 35, sidebar: 27, footer: 29, icon: 24, toolbar: 41 })
check('independent overrides', { sidebar_size: 11, header_size: 24, footer_size: 20, ui_scale: 80, toolbar_pct: 75 },
    { header: 19, sidebar: 9, footer: 16, icon: 13, toolbar: 13 })
check('out of range and malformed preferences', { sidebar_size: 99, header_size: 'large', ui_scale: 500, toolbar_pct: 2 },
    { header: 29, sidebar: 30, footer: 23, icon: 24, toolbar: 25 })
