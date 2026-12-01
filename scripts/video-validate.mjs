import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

// Use the parsers shipped by the pinned HyperFrames installation, never eval/VM.
const require = createRequire(new URL('../render/package.json', import.meta.url));
const { parse: parseJs } = require('acorn');
const cssTree = require('css-tree');
const names = text => new Set(text.split(/\s+/));
const tags = names('svg g defs rect circle ellipse line polyline polygon path text tspan title desc linearGradient radialGradient stop clipPath mask marker pattern filter feGaussianBlur feOffset feBlend feColorMatrix feComponentTransfer feFuncR feFuncG feFuncB feFuncA feMerge feMergeNode feFlood feComposite feDropShadow');
const attributes = names('id class xmlns viewBox width height x y x1 y1 x2 y2 cx cy r rx ry dx dy d points transform preserveAspectRatio fill fill-opacity fill-rule stroke stroke-width stroke-opacity stroke-linecap stroke-linejoin stroke-miterlimit stroke-dasharray stroke-dashoffset opacity color font-family font-size font-weight font-style text-anchor dominant-baseline alignment-baseline letter-spacing word-spacing textLength lengthAdjust clip-path clip-rule mask filter marker-start marker-mid marker-end offset stop-color stop-opacity gradientUnits gradientTransform spreadMethod fx fy fr clipPathUnits maskUnits maskContentUnits markerWidth markerHeight refX refY orient markerUnits patternUnits patternContentUnits patternTransform pattern xlink strokeWidth style display visibility vector-effect paint-order shape-rendering text-rendering filterUnits primitiveUnits stdDeviation in in2 result mode type values operator k1 k2 k3 k4 slope intercept amplitude exponent tableValues flood-color flood-opacity color-interpolation-filters');
// No URL-bearing attributes except parsed CSS presentation values with local refs.
attributes.delete('xlink');
attributes.delete('pattern');
const cssProperties = names('fill fill-opacity fill-rule stroke stroke-width stroke-opacity stroke-linecap stroke-linejoin stroke-miterlimit stroke-dasharray stroke-dashoffset opacity color background background-color font font-family font-size font-weight font-style font-variant line-height text-anchor dominant-baseline alignment-baseline letter-spacing word-spacing clip-path clip-rule mask filter marker-start marker-mid marker-end stop-color stop-opacity flood-color flood-opacity display visibility vector-effect paint-order shape-rendering text-rendering transform transform-origin transform-box mix-blend-mode isolation');
const functions = names('rgb rgba hsl hsla hwb lab lch oklab oklch color calc min max clamp matrix matrix3d translate translateX translateY translate3d scale scaleX scaleY rotate rotateX rotateY rotateZ skew skewX skewY blur brightness contrast grayscale hue-rotate invert opacity saturate sepia drop-shadow');
const identifier = /^[A-Za-z_][A-Za-z0-9_-]*$/;
const fail = message => { throw new Error(message); };

function decodeEntities(value) {
  return value.replace(/&([^;]*);|&/g, (entity, body) => {
    const predefined = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };
    if (Object.hasOwn(predefined, body)) return predefined[body];
    if (!/^#(?:[0-9]+|x[0-9a-f]+)$/i.test(body ?? '')) fail('Unsupported SVG entity.');
    const code = body[1].toLowerCase() === 'x' ? parseInt(body.slice(2), 16) : Number(body.slice(1));
    if (!Number.isInteger(code) || code < 32 && ![9, 10, 13].includes(code) || code > 0x10ffff || code >= 0xd800 && code <= 0xdfff) fail('Invalid SVG entity.');
    return String.fromCodePoint(code);
  });
}

function validateCss(source, context = 'stylesheet') {
  if (/[<>\0]/.test(source)) fail('Invalid CSS markup.');
  const ast = cssTree.parse(source, { context, onParseError: () => fail('Invalid CSS syntax.') });
  cssTree.walk(ast, node => {
    if (node.type === 'Raw' || node.type === 'Atrule') fail('CSS at-rules and unparsed values are unsupported; animate with GSAP.');
    if (node.type === 'Declaration' && !cssProperties.has(node.property)) fail(`Unsupported CSS property: ${node.property}.`);
    if (node.type === 'Url' && !/^#[A-Za-z_][A-Za-z0-9_-]*$/.test(node.value)) fail('CSS resources must be local SVG #references.');
    if (node.type === 'Function' && !functions.has(node.name)) fail(`Unsupported CSS function: ${node.name}.`);
  });
}

function validateSvg(source) {
  // Strict, deliberately small XML grammar. Reject browser error recovery,
  // declarations, namespaces and integration points rather than sanitizing them.
  let at = 0;
  let roots = 0;
  let count = 0;
  const stack = [];
  const ids = new Set();
  const classes = new Set();
  const take = pattern => {
    const match = pattern.exec(source.slice(at));
    if (!match) fail('Invalid SVG structure.');
    at += match[0].length;
    return match[0];
  };
  while (at < source.length) {
    if (++count > 20_000 || stack.length > 64) fail('SVG structure is too complex.');
    if (source[at] !== '<') {
      const text = take(/^[^<]+/);
      decodeEntities(text);
      if (!stack.length && text.trim()) fail('Text outside SVG.');
      continue;
    }
    if (source.startsWith('<!--', at)) {
      take(/^<!--(?:[^-]|-(?!-))*-->/);
      continue;
    }
    if (source.startsWith('</', at)) {
      at += 2;
      const name = take(/^[A-Za-z][A-Za-z0-9]*/);
      take(/^[\t\r\n ]*>/);
      if (stack.pop() !== name) fail('Mismatched SVG closing tag.');
      continue;
    }
    at++;
    const name = take(/^[A-Za-z][A-Za-z0-9]*/);
    if (!tags.has(name)) fail(`Unsupported <${name}>; use static SVG and GSAP animation.`);
    if (!stack.length && (name !== 'svg' || ++roots !== 1)) fail('Exactly one SVG root is required.');
    if (['title', 'desc'].includes(stack.at(-1))) fail('SVG title/desc must contain only text.');
    const seen = new Set();
    while (!source.startsWith('/>', at) && source[at] !== '>') {
      take(/^[\t\r\n ]+/);
      if (source.startsWith('/>', at) || source[at] === '>') break;
      const key = take(/^[A-Za-z][A-Za-z0-9:-]*/);
      if (!attributes.has(key) || seen.has(key.toLowerCase())) fail(`Unsupported or duplicate SVG attribute: ${key}.`);
      seen.add(key.toLowerCase());
      take(/^[\t\r\n ]*=[\t\r\n ]*/);
      const quoted = take(/^(?:"[^"<]*"|'[^'<]*')/);
      const value = decodeEntities(quoted.slice(1, -1));
      if (/[\0-\x08\x0b\x0c\x0e-\x1f]/.test(value)) fail('Invalid SVG attribute character.');
      if (key === 'xmlns' && (name !== 'svg' || value !== 'http://www.w3.org/2000/svg')) fail('Unsupported SVG namespace.');
      if (key === 'id') {
        if (!identifier.test(value) || value === 'main' || value.startsWith('__') || ids.has(value)) fail('Invalid, reserved or duplicate SVG id.');
        ids.add(value);
      }
      if (key === 'class') for (const token of value.trim().split(/\s+/)) {
        if (!identifier.test(token)) fail('Invalid SVG class.');
        classes.add(token);
      }
      if (key === 'style') validateCss(value, 'declarationList');
      else if (cssProperties.has(key)) validateCss(`${key}:${value}`, 'declarationList');
    }
    if (source.startsWith('/>', at)) at += 2;
    else { at++; stack.push(name); }
  }
  if (roots !== 1 || stack.length) fail('Incomplete SVG structure.');
  return { ids, classes };
}

const tweenProperties = names('x y z xPercent yPercent rotation rotationX rotationY rotationZ scale scaleX scaleY skewX skewY opacity autoAlpha transformOrigin svgOrigin smoothOrigin force3D fill stroke strokeWidth strokeDasharray strokeDashoffset duration delay repeat repeatDelay yoyo ease stagger immediateRender overwrite attr css text');
const mathMethods = names('abs acos asin atan atan2 ceil cos exp floor log max min pow round sign sin sqrt tan trunc');
const mathConstants = names('PI E SQRT2 SQRT1_2 LN2 LN10 LOG2E LOG10E');

function validateAnimation(source, svg, duration) {
  if (/<\/script|<!--|-->/i.test(source)) fail('Invalid script markup.');
  const ast = parseJs(source, { ecmaVersion: 2022, sourceType: 'script' });
  const bindings = new Map();
  const removals = [];
  let tweens = 0;
  let nodes = 0;
  const numeric = (node, parameter) => {
    if (!node || ++nodes > 50_000) fail('Animation expression is too complex.');
    if (node.type === 'Literal' && typeof node.value === 'number' && Number.isFinite(node.value) && Math.abs(node.value) <= 1e9) return;
    if (node.type === 'Identifier' && (node.name === parameter || bindings.get(node.name) === 'number')) return;
    if (node.type === 'UnaryExpression' && ['+', '-'].includes(node.operator)) return numeric(node.argument, parameter);
    if (node.type === 'BinaryExpression' && ['+', '-', '*', '/', '%', '**'].includes(node.operator)) {
      numeric(node.left, parameter); numeric(node.right, parameter); return;
    }
    if (node.type === 'MemberExpression' && !node.computed && node.object.type === 'Identifier' && node.object.name === 'Math' && mathConstants.has(node.property.name)) return;
    if (node.type === 'CallExpression' && node.callee.type === 'MemberExpression' && !node.callee.computed && node.callee.object.type === 'Identifier' && node.callee.object.name === 'Math' && mathMethods.has(node.callee.property.name) && node.arguments.length <= 4) {
      for (const arg of node.arguments) numeric(arg, parameter);
      return;
    }
    fail('Only numeric expressions and pure Math easing are supported.');
  };
  const properties = (node, kind = 'tween') => {
    if (node?.type !== 'ObjectExpression') fail('Tween values must be literal objects.');
    const seen = new Set();
    for (const prop of node.properties) {
      if (prop.type !== 'Property' || prop.computed || prop.method || prop.kind !== 'init') fail('Computed properties, methods, getters and spreads are unsupported.');
      const key = prop.key.type === 'Identifier' ? prop.key.name : prop.key.value;
      if (prop.shorthand && !(key === 'ease' && prop.value.type === 'Identifier' && prop.value.name === 'ease' && bindings.get('ease') === 'ease')) fail('Only a declared pure easing function may use shorthand.');
      if (typeof key !== 'string' || seen.has(key)) fail('Invalid or duplicate tween property.');
      seen.add(key);
      const value = prop.value;
      if (kind === 'attr' ? !attributes.has(key) || ['style', 'id', 'class', 'xmlns'].includes(key) : kind === 'css' ? !tweenProperties.has(key) || ['attr', 'css', 'text'].includes(key) : !tweenProperties.has(key)) fail(`Unsupported tween property: ${key}.`);
      if (key === 'attr' || key === 'css') { properties(value, key); continue; }
      if (key === 'ease' && value.type === 'Identifier' && bindings.get(value.name) === 'ease') continue;
      if (key === 'text') {
        // TextPlugin writes innerHTML. Only plain text may reach it.
        if (value.type !== 'Literal' || typeof value.value !== 'string' || /[<&]/.test(value.value)) fail('TextPlugin accepts plain text only.');
        continue;
      }
      if (value.type === 'Literal' && typeof value.value === 'string') {
        if (key === 'ease') {
          if (!/^(?:none|linear|power[0-4](?:\.in|\.out|\.inOut)?|sine(?:\.in|\.out|\.inOut)?|expo(?:\.in|\.out|\.inOut)?|circ(?:\.in|\.out|\.inOut)?|back(?:\.in|\.out|\.inOut)?|bounce(?:\.in|\.out|\.inOut)?|elastic(?:\.in|\.out|\.inOut)?)(?:\([0-9., ]+\))?$/.test(value.value)) fail('Unsupported easing.');
        } else {
          if (/[<>&]/.test(value.value)) fail('Invalid tween value.');
          validateCss(value.value, 'value');
        }
      } else if (value.type === 'Literal' && typeof value.value === 'boolean' && ['yoyo', 'immediateRender', 'smoothOrigin', 'force3D', 'overwrite'].includes(key)) {
        continue;
      } else {
        numeric(value);
        if (['duration', 'delay', 'repeat', 'repeatDelay', 'stagger'].includes(key) && (value.type !== 'Literal' || value.value < 0 || value.value > duration)) fail('Tween timing must be bounded and literal.');
      }
    }
  };
  const call = node => {
    if (node?.type !== 'CallExpression' || node.optional || node.callee.type !== 'MemberExpression' || node.callee.computed || node.callee.optional) fail('Only tl.to/from/fromTo/set calls are supported.');
    const member = node.callee;
    if (member.object.type === 'CallExpression') call(member.object);
    else if (member.object.type !== 'Identifier' || member.object.name !== 'tl') fail('Only the host timeline is accessible.');
    const method = member.property.name;
    const args = node.arguments;
    const threeArgFromTo = method === 'fromTo' && args.length === 3 && args[2].type !== 'ObjectExpression';
    if (!['to', 'from', 'fromTo', 'set'].includes(method) || args.length < 2 || args.length > (method === 'fromTo' ? 4 : 3)) fail('Unsupported timeline method or arguments.');
    const target = args[0];
    if (target.type !== 'Literal' || typeof target.value !== 'string') fail('Timeline targets must be SVG selectors.');
    for (const selector of target.value.split(',')) {
      const match = /^\s*([#.])([A-Za-z_][A-Za-z0-9_-]*)\s*$/.exec(selector);
      if (!match || !(match[1] === '#' ? svg.ids : svg.classes).has(match[2])) fail('Timeline selector must name an existing SVG id/class.');
    }
    properties(args[1]);
    if (method === 'fromTo' && !threeArgFromTo) properties(args[2]);
    const position = args[method === 'fromTo' && !threeArgFromTo ? 3 : 2];
    if (position) {
      if (position.type !== 'Literal' || typeof position.value !== 'number' || !Number.isFinite(position.value) || position.value < 0 || position.value > duration) fail('Timeline positions must be absolute seconds within the video.');
    }
    if (++tweens > 2000) fail('Too many tweens.');
  };
  for (const statement of ast.body) {
    if (statement.type === 'EmptyStatement') continue;
    if (statement.type === 'ExpressionStatement') { call(statement.expression); continue; }
    if (statement.type !== 'VariableDeclaration') fail('Only declarations and timeline calls are supported.');
    for (const declaration of statement.declarations) {
      if (declaration.id.type !== 'Identifier') fail('Destructuring is unsupported.');
      const name = declaration.id.name;
      const value = declaration.init;
      if (name === 'tl' && statement.declarations.length === 1 && value?.type === 'CallExpression' && value.callee.type === 'MemberExpression' && !value.callee.computed && value.callee.object.name === 'gsap' && value.callee.property.name === 'timeline' && value.arguments.length === 1) {
        const options = value.arguments[0];
        const prop = options.type === 'ObjectExpression' && options.properties.length === 1 && options.properties[0];
        if (removals.length || !prop || prop.type !== 'Property' || prop.computed || prop.method || prop.kind !== 'init' || (prop.key.name ?? prop.key.value) !== 'paused' || prop.value.type !== 'Literal' || prop.value.value !== true) fail('Only the host paused timeline declaration is supported.');
        removals.push([statement.start, statement.end]);
        continue;
      }
      if (!identifier.test(name) || ['tl', 'gsap', 'Math', 'window', 'document', 'globalThis', 'TextPlugin'].includes(name) || bindings.has(name)) fail('Invalid or reserved animation binding.');
      if (value?.type === 'ArrowFunctionExpression' && !value.async && value.params.length === 1 && value.params[0].type === 'Identifier' && !['Math', 'tl', 'gsap'].includes(value.params[0].name)) {
        numeric(value.body, value.params[0].name); bindings.set(name, 'ease');
      } else { numeric(value); bindings.set(name, 'number'); }
    }
  }
  if (!tweens) fail('At least one GSAP tween is required.');
  let normalized = source;
  for (const [start, end] of removals.reverse()) normalized = normalized.slice(0, start) + normalized.slice(end);
  return normalized;
}

export function validateComposition(composition) {
  if (!composition || !Number.isFinite(composition.duration) || composition.duration < 3 || composition.duration > 30 || typeof composition.title !== 'string' || !composition.title.trim() || !['svg', 'css', 'animation', 'summary'].every(key => typeof composition[key] === 'string') || !['storyboard', 'warnings'].every(key => Array.isArray(composition[key]) && composition[key].length <= 200 && composition[key].every(item => typeof item === 'string')) || Buffer.byteLength(JSON.stringify(composition)) > 250_000) fail('Invalid or oversized composition.');
  const svg = validateSvg(composition.svg);
  validateCss(composition.css);
  return { animation: validateAnimation(composition.animation, svg, composition.duration) };
}

export function buildHtml(composition) {
  const { animation } = validateComposition(composition);
  const svg=composition.svg.replace(/\b(x|y|x1|x2|y1|y2|cx|cy|r|rx|ry|width|height)\s*=\s*(["'])([^"']+)\2/g, (whole, name, quote, value) => {
    try {
      if(value.length>128||!/^[0-9. +*/()-]+$/.test(value))return whole;
      const parsed=parseJs(value,{ecmaVersion:2022});
      if(parsed.body.length!==1||parsed.body[0].type!=='ExpressionStatement')return whole;
      const number=node=>{
        if(node.type==='Literal'&&typeof node.value==='number')return node.value;
        if(node.type==='UnaryExpression'&&['+','-'].includes(node.operator))return (node.operator==='-'?-1:1)*number(node.argument);
        if(node.type==='BinaryExpression'&&['+','-','*','/'].includes(node.operator)){
          const a=number(node.left),b=number(node.right);
          return node.operator==='+'?a+b:node.operator==='-'?a-b:node.operator==='*'?a*b:a/b;
        }
        throw new Error('not arithmetic');
      };
      const result=number(parsed.body[0].expression);
      return Number.isFinite(result)?`${name}="${result}"`:whole;
    } catch { return whole; }
  });
  return `<!doctype html><html lang="vi"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline' 'self'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src 'none'; base-uri 'none'; form-action 'none'"><style>html,body{margin:0;width:1280px;height:720px;overflow:hidden;background:#081726;font-family:Arial,sans-serif}#main{position:relative;width:1280px;height:720px}svg{display:block;width:1280px;height:720px;background:#f8fafc}${composition.css}</style></head><body><div id="main" data-composition-id="main" data-start="0" data-duration="${composition.duration}" data-width="1280" data-height="720">${svg}</div><script src="assets/gsap.min.js"></script><script src="assets/TextPlugin.min.js"></script><script>gsap.registerPlugin(TextPlugin);const tl=gsap.timeline({paused:true});const nativeFromTo=tl.fromTo;tl.fromTo=function(target,fromVars,toVars,position){if(typeof toVars==='number'||typeof toVars==='string')return this.to(target,fromVars,toVars);return nativeFromTo.call(this,target,fromVars,toVars,position);};\n${animation}\n;tl.to({}, {duration:0.001},${composition.duration - 0.001});window.__timelines={main:tl};</script></body></html>`;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  try {
    let bytes = 0;
    const chunks = [];
    for await (const chunk of process.stdin) {
      if ((bytes += chunk.length) > 250_000) fail('Composition is too large.');
      chunks.push(chunk);
    }
    process.stdout.write(JSON.stringify(validateComposition(JSON.parse(Buffer.concat(chunks).toString('utf8')))));
  } catch (error) {
    process.stderr.write(String(error.message).slice(0, 500));
    process.exitCode = 1;
  }
}
