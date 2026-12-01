use rquickjs::{Context, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    #[serde(default)]
    pub error: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptLog {
    pub level: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScriptOutput {
    #[serde(default)]
    pub request: Value,
    #[serde(default)]
    pub vars: Map<String, Value>,
    #[serde(default)]
    pub env: Map<String, Value>,
    #[serde(default)]
    pub tests: Vec<TestResult>,
    #[serde(default)]
    pub logs: Vec<ScriptLog>,
    #[serde(default)]
    pub error: Option<String>,
}

const PRELUDE: &str = r#"
(function (__input) {
  const __out = { tests: [], logs: [], error: null };
  const __vars = __input.vars || {};
  const __env = __input.env || {};
  const __req = __input.request || { method: "GET", url: "", headers: {}, body: "" };
  const __fmt = (v) => { try { return typeof v === "string" ? JSON.stringify(v) : JSON.stringify(v) ?? String(v); } catch (e) { return String(v); } };
  const __log = (level) => (...args) => __out.logs.push({ level, text: args.map((a) => typeof a === "string" ? a : __fmt(a)).join(" ") });
  const console = { log: __log("log"), info: __log("info"), warn: __log("warn"), error: __log("error"), debug: __log("log") };
  const __deep = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const __type = (v) => v === null ? "null" : Array.isArray(v) ? "array" : typeof v;
  class Assertion {
    constructor(actual, negate) { this.actual = actual; this.negate = negate; }
    check(ok, message) { if (Boolean(ok) === this.negate) throw new Error((this.negate ? "not: " : "") + message); return this; }
    get to() { return this; } get be() { return this; } get been() { return this; } get is() { return this; }
    get that() { return this; } get which() { return this; } get and() { return this; } get has() { return this; }
    get have() { return this; } get with() { return this; } get at() { return this; } get of() { return this; }
    get same() { return this; } get deep() { return this; } get does() { return this; } get still() { return this; }
    get not() { return new Assertion(this.actual, !this.negate); }
    get ok() { return this.check(this.actual, `expected ${__fmt(this.actual)} to be truthy`); }
    get true() { return this.check(this.actual === true, `expected ${__fmt(this.actual)} to be true`); }
    get false() { return this.check(this.actual === false, `expected ${__fmt(this.actual)} to be false`); }
    get null() { return this.check(this.actual === null, `expected ${__fmt(this.actual)} to be null`); }
    get undefined() { return this.check(this.actual === undefined, `expected ${__fmt(this.actual)} to be undefined`); }
    get exist() { return this.check(this.actual !== null && this.actual !== undefined, `expected value to exist`); }
    get empty() {
      const a = this.actual;
      const empty = a == null || (typeof a === "string" || Array.isArray(a) ? a.length === 0 : typeof a === "object" ? Object.keys(a).length === 0 : false);
      return this.check(empty, `expected ${__fmt(a)} to be empty`);
    }
    equal(v) { return this.check(this.actual === v, `expected ${__fmt(this.actual)} to equal ${__fmt(v)}`); }
    equals(v) { return this.equal(v); } eq(v) { return this.equal(v); }
    eql(v) { return this.check(__deep(this.actual, v), `expected ${__fmt(this.actual)} to deeply equal ${__fmt(v)}`); }
    above(n) { return this.check(this.actual > n, `expected ${__fmt(this.actual)} to be above ${n}`); }
    gt(n) { return this.above(n); } greaterThan(n) { return this.above(n); }
    below(n) { return this.check(this.actual < n, `expected ${__fmt(this.actual)} to be below ${n}`); }
    lt(n) { return this.below(n); } lessThan(n) { return this.below(n); }
    least(n) { return this.check(this.actual >= n, `expected ${__fmt(this.actual)} to be at least ${n}`); }
    gte(n) { return this.least(n); }
    most(n) { return this.check(this.actual <= n, `expected ${__fmt(this.actual)} to be at most ${n}`); }
    lte(n) { return this.most(n); }
    within(a, b) { return this.check(this.actual >= a && this.actual <= b, `expected ${__fmt(this.actual)} to be within ${a}..${b}`); }
    a(type) { return this.check(__type(this.actual) === String(type).toLowerCase(), `expected ${__fmt(this.actual)} to be a ${type}`); }
    an(type) { return this.a(type); }
    instanceOf(type) { return this.check(this.actual instanceof type, `expected value to be an instance of ${type && type.name}`); }
    include(v) {
      const a = this.actual;
      const has = typeof a === "string" ? a.includes(v) : Array.isArray(a) ? a.some((x) => __deep(x, v)) : a && typeof a === "object" ? Object.keys(v || {}).every((k) => __deep(a[k], v[k])) : false;
      return this.check(has, `expected ${__fmt(a)} to include ${__fmt(v)}`);
    }
    includes(v) { return this.include(v); } contain(v) { return this.include(v); } contains(v) { return this.include(v); }
    property(name, value) {
      const a = this.actual;
      const has = a != null && Object.prototype.hasOwnProperty.call(Object(a), name);
      if (arguments.length < 2) return this.check(has, `expected ${__fmt(a)} to have property ${__fmt(name)}`);
      return this.check(has && __deep(a[name], value), `expected property ${__fmt(name)} to equal ${__fmt(value)}`);
    }
    keys(...names) { const list = names.flat(); return this.check(this.actual && list.every((k) => k in this.actual), `expected ${__fmt(this.actual)} to have keys ${__fmt(list)}`); }
    lengthOf(n) { return this.check(this.actual != null && this.actual.length === n, `expected length ${this.actual && this.actual.length} to be ${n}`); }
    length(n) { return this.lengthOf(n); }
    match(re) { return this.check(new RegExp(re).test(String(this.actual)), `expected ${__fmt(this.actual)} to match ${re}`); }
    oneOf(list) { return this.check(list.some((x) => __deep(x, this.actual)), `expected ${__fmt(this.actual)} to be one of ${__fmt(list)}`); }
    status(code) { return this.check(res && res.status === code, `expected status ${res && res.status} to be ${code}`); }
  }
  const expect = (actual) => new Assertion(actual, false);
  const assert = (value, message) => { if (!value) throw new Error(message || "assertion failed"); };
  const test = (name, fn) => {
    try { fn(); __out.tests.push({ name: String(name), passed: true, error: "" }); }
    catch (e) { __out.tests.push({ name: String(name), passed: false, error: String(e && e.message || e) }); }
  };
  const __headerKey = (name) => Object.keys(__req.headers).find((k) => k.toLowerCase() === String(name).toLowerCase());
  const req = {
    get url() { return __req.url; }, set url(v) { __req.url = String(v); },
    get method() { return __req.method; }, set method(v) { __req.method = String(v).toUpperCase(); },
    get headers() { return __req.headers; },
    get body() { return req.getBody(); },
    getUrl() { return __req.url; }, setUrl(v) { __req.url = String(v); },
    getMethod() { return __req.method; }, setMethod(v) { __req.method = String(v).toUpperCase(); },
    getHeader(name) { const k = __headerKey(name); return k === undefined ? undefined : __req.headers[k]; },
    getHeaders() { return __req.headers; },
    setHeader(name, value) { const k = __headerKey(name); if (k !== undefined) delete __req.headers[k]; __req.headers[name] = String(value); },
    setHeaders(all) { __req.headers = Object.assign({}, all); },
    deleteHeader(name) { const k = __headerKey(name); if (k !== undefined) delete __req.headers[k]; },
    getBody() { try { return JSON.parse(__req.body); } catch (e) { return __req.body; } },
    setBody(v) { __req.body = typeof v === "string" ? v : JSON.stringify(v, null, 2); },
  };
  const __raw = __input.response;
  let __body = __raw ? __raw.body : undefined;
  if (__raw) { try { __body = JSON.parse(__raw.body); } catch (e) { __body = __raw.body; } }
  const res = __raw ? {
    status: __raw.status, statusText: __raw.statusText, headers: __raw.headers, body: __body, responseTime: __raw.responseTime,
    getStatus() { return __raw.status; }, getStatusText() { return __raw.statusText; },
    getHeader(name) { const k = Object.keys(__raw.headers).find((h) => h.toLowerCase() === String(name).toLowerCase()); return k === undefined ? undefined : __raw.headers[k]; },
    getHeaders() { return __raw.headers; }, getBody() { return __body; }, getResponseTime() { return __raw.responseTime; },
  } : undefined;
  const bru = {
    getVar(n) { return __vars[n]; }, setVar(n, v) { __vars[n] = v == null ? "" : typeof v === "string" ? v : JSON.stringify(v); },
    deleteVar(n) { delete __vars[n]; }, hasVar(n) { return n in __vars; },
    getEnvVar(n) { return __env[n]; }, setEnvVar(n, v) { __env[n] = v == null ? "" : typeof v === "string" ? v : JSON.stringify(v); },
    getEnvName() { return __input.envName || ""; },
    interpolate(s) { return String(s).replace(/\{\{\s*([^{}]+?)\s*\}\}/g, (m, n) => n in __vars ? __vars[n] : n in __env ? __env[n] : m); },
    sleep() {},
  };
  const pm = {
    test, expect,
    environment: { get: bru.getEnvVar, set: bru.setEnvVar, has: (n) => n in __env, unset: (n) => { delete __env[n]; } },
    variables: { get: (n) => n in __vars ? __vars[n] : __env[n], set: bru.setVar, has: (n) => n in __vars || n in __env, unset: bru.deleteVar },
    globals: { get: bru.getVar, set: bru.setVar },
    collectionVariables: { get: bru.getVar, set: bru.setVar },
    request: { get url() { return __req.url; }, get method() { return __req.method; }, headers: { add: (h) => req.setHeader(h.key, h.value), upsert: (h) => req.setHeader(h.key, h.value), remove: (n) => req.deleteHeader(n) } },
    response: __raw ? { code: __raw.status, status: __raw.statusText, responseTime: __raw.responseTime, headers: { get: (n) => res.getHeader(n) }, json: () => __body, text: () => __raw.body, to: { have: { status: (c) => expect(__raw.status).to.equal(c) } } } : undefined,
  };
  const __run = (label, fn) => { try { fn(); } catch (e) { __out.error = `${label}: ${String(e && e.message || e)}`; } };
  __USER__
  const __assertions = __input.assertions || [];
  for (const a of __assertions) {
    const label = `${a.expr} ${a.op}${a.value === undefined ? "" : " " + a.value}`;
    try {
      const actual = (new Function("res", "req", "bru", `return (${a.expr});`))(res, req, bru);
      let expected = a.value;
      if (typeof expected === "string") {
        const t = expected.trim();
        if (t === "true" || t === "false") expected = t === "true";
        else if (t === "null") expected = null;
        else if (t !== "" && !isNaN(Number(t))) expected = Number(t);
        else if (/^".*"$/.test(t) || /^'.*'$/.test(t)) expected = t.slice(1, -1);
        else expected = t;
      }
      const list = () => String(a.value).split(",").map((x) => x.trim()).map((x) => isNaN(Number(x)) ? x.replace(/^["']|["']$/g, "") : Number(x));
      const ops = {
        eq: () => __deep(actual, expected), neq: () => !__deep(actual, expected),
        gt: () => actual > expected, gte: () => actual >= expected, lt: () => actual < expected, lte: () => actual <= expected,
        in: () => list().some((x) => __deep(x, actual)), notIn: () => !list().some((x) => __deep(x, actual)),
        contains: () => (typeof actual === "string" || Array.isArray(actual)) && actual.includes(expected),
        notContains: () => !((typeof actual === "string" || Array.isArray(actual)) && actual.includes(expected)),
        length: () => actual != null && actual.length === expected,
        matches: () => new RegExp(a.value).test(String(actual)), notMatches: () => !new RegExp(a.value).test(String(actual)),
        startsWith: () => String(actual).startsWith(expected), endsWith: () => String(actual).endsWith(expected),
        isEmpty: () => actual == null || actual.length === 0 || (typeof actual === "object" && Object.keys(actual).length === 0),
        isNotEmpty: () => !(actual == null || actual.length === 0 || (typeof actual === "object" && Object.keys(actual).length === 0)),
        isNull: () => actual === null, isUndefined: () => actual === undefined, isDefined: () => actual !== undefined,
        isTruthy: () => Boolean(actual), isFalsy: () => !actual,
        isJson: () => actual !== null && typeof actual === "object", isNumber: () => typeof actual === "number",
        isString: () => typeof actual === "string", isBoolean: () => typeof actual === "boolean", isArray: () => Array.isArray(actual),
      };
      const op = ops[a.op];
      if (!op) throw new Error(`unknown operator ${a.op}`);
      __out.tests.push({ name: `assert: ${label}`, passed: Boolean(op()), error: op() ? "" : `got ${__fmt(actual)}` });
    } catch (e) {
      __out.tests.push({ name: `assert: ${label}`, passed: false, error: String(e && e.message || e) });
    }
  }
  __out.request = __req; __out.vars = __vars; __out.env = __env;
  return JSON.stringify(__out);
})
"#;

pub struct Assertion {
    pub expr: String,
    pub op: String,
    pub value: Option<String>,
}

pub fn parse_assertion(expr: &str, rule: &str) -> Assertion {
    let rule = rule.trim();
    let (op, value) = match rule.split_once(char::is_whitespace) {
        Some((op, value)) => (op.to_string(), Some(value.trim().to_string())),
        None => (rule.to_string(), None),
    };
    Assertion { expr: expr.trim().to_string(), op, value }
}

pub fn run(blocks: &[(&str, &str)], input: Value, assertions: &[Assertion]) -> ScriptOutput {
    run_with_limit(blocks, input, assertions, std::time::Duration::from_secs(10))
}

pub fn run_with_limit(blocks: &[(&str, &str)], input: Value, assertions: &[Assertion], limit: std::time::Duration) -> ScriptOutput {
    let mut body = String::new();
    for (label, code) in blocks {
        if code.trim().is_empty() {
            continue;
        }
        body.push_str(&format!("__run({}, function () {{\n{}\n}});\n", serde_json::to_string(label).unwrap_or_default(), code));
    }
    let mut input = input;
    if let Value::Object(map) = &mut input {
        map.insert(
            "assertions".into(),
            Value::Array(assertions.iter().map(|assertion| json!({ "expr": assertion.expr, "op": assertion.op, "value": assertion.value })).collect()),
        );
    }
    let source = format!("{}({})", PRELUDE.replace("__USER__", &body), serde_json::to_string(&input.to_string()).map(|text| format!("JSON.parse({text})")).unwrap_or_default());
    let evaluated = (|| -> Result<String, String> {
        let runtime = Runtime::new().map_err(|error| error.to_string())?;
        runtime.set_memory_limit(64 * 1024 * 1024);
        runtime.set_max_stack_size(1024 * 1024);
        let deadline = std::time::Instant::now() + limit;
        runtime.set_interrupt_handler(Some(Box::new(move || std::time::Instant::now() > deadline)));
        let context = Context::full(&runtime).map_err(|error| error.to_string())?;
        context.with(|ctx| match ctx.eval::<String, _>(source.as_str()) {
            Ok(text) => Ok(text),
            Err(rquickjs::Error::Exception) => {
                let caught = ctx.catch();
                Err(caught.as_exception().map(|exception| exception.message().unwrap_or_default()).unwrap_or_else(|| "script error".into()))
            }
            Err(error) => Err(error.to_string()),
        })
    })();
    match evaluated.and_then(|text| serde_json::from_str::<ScriptOutput>(&text).map_err(|error| error.to_string())) {
        Ok(output) => output,
        Err(error) => ScriptOutput { error: Some(error), ..ScriptOutput::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Value {
        json!({
            "request": { "method": "GET", "url": "{{host}}/users", "headers": { "Accept": "*/*" }, "body": "" },
            "response": { "status": 200, "statusText": "OK", "headers": { "content-type": "application/json" }, "body": "{\"data\":[{\"id\":7}],\"total\":1}", "responseTime": 42 },
            "vars": {},
            "env": { "host": "http://a.test" }
        })
    }

    #[test]
    fn pre_request_scripts_change_the_request_and_variables() {
        let output = run(&[("pre-request", "req.setHeader('X-Trace', 'on'); req.setUrl(req.getUrl() + '?x=1'); bru.setVar('started', 1); console.log('hi', {a: 1});")], input(), &[]);
        assert_eq!(output.error, None);
        assert_eq!(output.request["url"], "{{host}}/users?x=1");
        assert_eq!(output.request["headers"]["X-Trace"], "on");
        assert_eq!(output.vars["started"], "1");
        assert_eq!(output.logs, vec![ScriptLog { level: "log".into(), text: "hi {\"a\":1}".into() }]);
    }

    #[test]
    fn tests_report_passes_and_failures() {
        let code = "test('status is 200', () => expect(res.status).to.equal(200));\n\
                    test('has data', () => { expect(res.body.data).to.be.an('array').with.lengthOf(1); expect(res.body).to.have.property('total', 1); });\n\
                    test('fails', () => expect(res.getHeader('Content-Type')).to.include('xml'));\n\
                    pm.test('pm works', () => pm.expect(pm.response.json().data[0].id).to.eql(7));\n\
                    bru.setEnvVar('token', 'abc');";
        let output = run(&[("tests", code)], input(), &[]);
        assert_eq!(output.error, None);
        let summary: Vec<(String, bool)> = output.tests.iter().map(|test| (test.name.clone(), test.passed)).collect();
        assert_eq!(
            summary,
            vec![("status is 200".into(), true), ("has data".into(), true), ("fails".into(), false), ("pm works".into(), true)]
        );
        assert!(output.tests[2].error.contains("to include \"xml\""));
        assert_eq!(output.env["token"], "abc");
    }

    #[test]
    fn evaluates_bruno_assertions() {
        let assertions = vec![
            parse_assertion("res.status", "eq 200"),
            parse_assertion("res.body.data[0].id", "gt 5"),
            parse_assertion("res.body.total", "in 1, 2"),
            parse_assertion("res.headers['content-type']", "contains json"),
            parse_assertion("res.body.data", "isArray"),
            parse_assertion("res.status", "eq 404"),
        ];
        let output = run(&[], input(), &assertions);
        let passed: Vec<bool> = output.tests.iter().map(|test| test.passed).collect();
        assert_eq!(passed, vec![true, true, true, true, true, false]);
        assert_eq!(output.tests[5].name, "assert: res.status eq 404");
        assert_eq!(output.tests[5].error, "got 200");
    }

    #[test]
    fn reports_syntax_errors_and_stops_runaway_loops() {
        let broken = run(&[("tests", "test('x', () => {")], input(), &[]);
        assert!(broken.error.is_some());
        let looped = run_with_limit(&[("pre-request", "while (true) {}")], input(), &[], std::time::Duration::from_millis(200));
        assert!(looped.error.is_some());
    }
}
