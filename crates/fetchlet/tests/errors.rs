#![cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]

//! What Rust learns of a failed call: the fields of the exception, the same
//! on every engine, and failures that are not exceptions.

use fetchlet::{App, Backend, Error, FunctionError, Functions, HostServices, JsError, Module};

const SOURCE: &str = r#"
globalThis.fetchletExports = {
  coded() {
    throw Object.assign(new RangeError("too far"), { code: "E_FAR" });
  },
  async rejected() {
    await null;
    throw new TypeError("later");
  },
  text() { throw "just text"; },
  nothing() { throw undefined; },
  object() { throw { code: 7, message: 7 }; },
  hostile() {
    throw { get message() { throw new Error("getter"); }, toString() { throw new Error("text"); } };
  },
  marked() { return "!{}"; },
  number() { return 1; },
  unserializable() {},
  async host() { await fetchlet.env.RUST.fail(); },
  patched() {
    Promise.prototype.then = () => { throw new Error("patched"); };
    return "kept";
  },
};
"#;

fn backends() -> Vec<Backend> {
    vec![
        #[cfg(feature = "quickjs")]
        Backend::quickjs(),
        #[cfg(feature = "boa")]
        Backend::boa(),
        #[cfg(feature = "v8")]
        Backend::v8(),
    ]
}

fn app(backend: Backend) -> fetchlet::Result<App> {
    let functions = Functions::new().typed("fail", |(): ()| async {
        Err::<(), _>(FunctionError::new("no such row").code("NOT_FOUND"))
    });
    App::builder(backend)
        .module(Module::new(SOURCE))
        .host_services(HostServices::new().functions("RUST", functions))
        .build()
}

async fn thrown(app: &mut App, export: &str) -> JsError {
    match app.call_json(export, &[]).await {
        Err(Error::JavaScript(error)) => *error,
        other => panic!("{export}: {other:?}"),
    }
}

#[tokio::test]
async fn an_exception_keeps_its_fields() -> anyhow::Result<()> {
    for backend in backends() {
        let mut app = app(backend)?;
        let error = thrown(&mut app, "coded").await;
        assert_eq!(error.name.as_deref(), Some("RangeError"));
        assert_eq!(error.message, "too far");
        assert_eq!(error.code.as_deref(), Some("E_FAR"));
        assert_eq!(error.to_string(), "RangeError: too far");
        if let Some(stack) = &error.stack {
            assert!(stack.contains("coded"), "{stack}");
        }

        let error = thrown(&mut app, "rejected").await;
        assert_eq!(error.to_string(), "TypeError: later");
        assert_eq!(error.code, None);

        // The code of a Rust function's error comes back to Rust.
        let error = thrown(&mut app, "host").await;
        assert_eq!(error.message, "no such row");
        assert_eq!(error.code.as_deref(), Some("NOT_FOUND"));
        assert!(app.is_reusable());
    }
    Ok(())
}

#[tokio::test]
async fn any_thrown_value_is_described() -> anyhow::Result<()> {
    for backend in backends() {
        let mut app = app(backend)?;
        for (export, message) in [
            ("text", "just text"),
            ("nothing", "undefined"),
            ("object", "[object Object]"),
            ("hostile", "an exception that does not convert to a string"),
        ] {
            let error = thrown(&mut app, export).await;
            assert_eq!(error, JsError::new(message), "{export}");
        }
        assert!(app.is_reusable());
    }
    Ok(())
}

#[tokio::test]
async fn failures_that_are_not_exceptions_have_their_own_kinds() -> anyhow::Result<()> {
    for backend in backends() {
        let mut app = app(backend)?;
        for export in ["missing", "toString"] {
            let error = app.call_json(export, &[]).await.unwrap_err();
            assert!(
                matches!(&error, Error::UnknownExport(name) if name == export),
                "{error:?}"
            );
        }
        for result in [
            app.call_args::<_, String>("number", ()).await.map(drop),
            app.call_json("unserializable", &[]).await.map(drop),
        ] {
            assert!(matches!(result, Err(Error::InvalidResult(_))), "{result:?}");
        }
        // Results are never read as failures.
        assert_eq!(app.call_args::<_, String>("marked", ()).await?, "!{}");
        assert_eq!(app.call_args::<_, String>("patched", ()).await?, "kept");
    }
    Ok(())
}

#[tokio::test]
async fn a_module_that_throws_reports_the_exception() -> anyhow::Result<()> {
    for backend in backends() {
        let built = App::builder(backend)
            .module(Module::new(
                r#"throw Object.assign(new RangeError("at load"), { code: "E_LOAD" });"#,
            ))
            .build();
        let Err(Error::JavaScript(error)) = built else {
            panic!("expected an exception");
        };
        assert_eq!(error.to_string(), "RangeError: at load");
        assert_eq!(error.code.as_deref(), Some("E_LOAD"));
    }
    Ok(())
}
