# api-factory-registry

> Make the things of an open set of kinds through a registry of factories that the owner passes in, not a global and not a `match` on a name

## Why It Matters

When the kinds are open (plugins, kinds that an extension brings, kinds a user names in a file), code must make a value from a name that it learns at run time. A `match` on the name in the core closes the set: each new kind changes the core. A global registry (`static REGISTRY: LazyLock<Mutex<...>>`) hides who can add and remove kinds, makes tests share state, and puts a lock on each lookup. A registry that is a plain value, owned by the session and passed to the code that needs it, keeps the set open, keeps tests apart, and shows each place that registers or unregisters a kind.

The factory itself is a trait when a kind needs state or several answers (its info, its latency, its ports, a slow start). It is a plain `fn` pointer when a kind is only a constructor. A blanket struct such as `FnFactory` turns the second into the first, so that the registry has one value type.

## Bad

```rust
// The core knows each kind: a new kind changes this function.
fn make_device(kind: &str, rate: f32) -> Option<Box<dyn Device>> {
    match kind {
        "gain" => Some(Box::new(Gain::new(rate))),
        "delay" => Some(Box::new(Delay::new(rate))),
        _ => None,
    }
}

// A global: each test shares it, and nothing shows who changed it.
static FACTORIES: LazyLock<Mutex<HashMap<String, fn(f32) -> Box<dyn Device>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
```

## Good

```rust
use std::collections::BTreeMap;
use std::rc::Rc;

pub trait DeviceFactory {
    fn info(&self) -> &DeviceInfo;
    fn create(&self, sample_rate: f32) -> anyhow::Result<Box<dyn Device>>;
    /// A default method keeps a simple kind short.
    fn latency(&self, _sample_rate: f32) -> u32 {
        0
    }
}

/// A kind that is only a constructor.
pub struct FnFactory {
    pub info: DeviceInfo,
    pub make: fn(f32) -> Box<dyn Device>,
}

impl DeviceFactory for FnFactory {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }
    fn create(&self, sample_rate: f32) -> anyhow::Result<Box<dyn Device>> {
        Ok((self.make)(sample_rate))
    }
}

/// A value, not a global. A `BTreeMap` gives a stable order for lists and tests.
#[derive(Default, Clone)]
pub struct Registry {
    factories: BTreeMap<String, Rc<dyn DeviceFactory>>,
}

impl Registry {
    pub fn with_builtins() -> Self {
        let mut registry = Self::default();
        crate::devices::register(&mut registry);
        registry
    }

    pub fn register(&mut self, factory: Rc<dyn DeviceFactory>) {
        self.factories.insert(factory.info().kind.clone(), factory);
    }

    pub fn unregister(&mut self, kind: &str) -> bool {
        self.factories.remove(kind).is_some()
    }

    pub fn create(&self, kind: &str, rate: f32) -> anyhow::Result<Box<dyn Device>> {
        let factory = self
            .factories
            .get(kind)
            .ok_or_else(|| anyhow::anyhow!("no device kind `{kind}`"))?;
        factory.create(rate)
    }
}
```

## In paw

- The registries are values that the session owns: `Registry` in `crates/paw-engine/src/device.rs`, the `ModRegistry` trait in paw-core, and `Kinds<F, S>` (the split kinds read the table of `crates/paw-types/src/chain/kinds.rs`) in `crates/paw-types/src/kinds.rs`. A new kind family uses `Kinds` or the same shape. It does not get a new global.
- A factory lives on the main thread. It makes the device there, and the device then goes to the audio thread in a message. No factory runs on the audio thread, because `create` allocates.
- An unknown kind is an error with the name in its message (`no device kind `x``), not a panic and not a silent `None`. A saved project with a kind that is not loaded still opens (ADR "Lanes are the truth"): the caller keeps the saved data and marks the device absent.
- Unregister removes the factory only. The things that it made go on until their owner drops them.
- Pick the map type on purpose: `BTreeMap` when a list or a test reads the order, `HashMap` when only lookups happen and the set is large.

Source: <https://refactoring.guru/design-patterns/abstract-factory/rust/example>, <https://refactoring.guru/design-patterns/factory-method/rust/example>

## See Also

- [trait-dyn-vs-generic](trait-dyn-vs-generic.md) - why the registry stores `dyn DeviceFactory`
- [trait-default-methods](trait-default-methods.md) - default methods keep a simple factory short
- [conc-thread-local](conc-thread-local.md) - no `static mut` and no hidden global state
- [api-sealed-trait](api-sealed-trait.md) - the opposite case: a closed set that outside crates must not extend
