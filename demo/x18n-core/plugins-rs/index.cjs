// Loads the wasm-bindgen (nodejs target) output built by `python-anything build`.
const native = require('./pkg/plugins_rs.js')
module.exports = native
