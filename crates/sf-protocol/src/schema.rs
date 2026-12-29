use schemars::JsonSchema;
use schemars::r#gen::{SchemaGenerator, SchemaSettings};
use serde_json::{Map, Value as Json, json};

use crate::{
    Changed, Configure, Form, GetIcon, Info, Initialize, List, Manifest, Meter, Notice,
    Notification, PROTOCOL_VERSION, Request, Resolve, RpcError, Run, Set, Shutdown, State, Status,
    Watch, Withdraw,
};

/// 插件協定的 JSON Schema (draft-07)：一行訊息要符合根節點，`plugin.json` 要符合 `Manifest`。
pub fn schema() -> Json {
    let mut builder = Builder {
        generator: SchemaSettings::draft07().into_generator(),
        messages: Map::new(),
    };

    let host = vec![
        builder.request::<Initialize>(),
        builder.request::<Configure>(),
        builder.request::<List>(),
        builder.request::<Resolve>(),
        builder.request::<Watch>(),
        builder.request::<Set>(),
        builder.request::<Run>(),
        builder.request::<GetIcon>(),
        builder.notification::<Shutdown>(),
    ];
    let mut plugin = vec![
        builder.notification::<State>(),
        builder.notification::<Meter>(),
        builder.notification::<Status>(),
        builder.notification::<Info>(),
        builder.notification::<Form>(),
        builder.notification::<Changed>(),
        builder.notification::<Notice>(),
        builder.notification::<Withdraw>(),
        builder.reply::<Initialize>(),
        builder.reply::<Configure>(),
        builder.reply::<List>(),
        builder.reply::<Resolve>(),
        builder.reply::<Watch>(),
        builder.reply::<Set>(),
        builder.reply::<Run>(),
        builder.reply::<GetIcon>(),
    ];
    let error = builder.schema_of::<RpcError>();
    plugin.push(builder.define(
        "errorReply".to_owned(),
        envelope(
            json!({ "id": { "type": "integer" }, "error": error }),
            &["id", "error"],
        ),
    ));
    builder.schema_of::<Manifest>();

    let Builder {
        mut generator,
        messages,
    } = builder;
    let mut definitions: Map<String, Json> = generator
        .take_definitions()
        .into_iter()
        .map(|(name, schema)| (name, schema.into_object().into_json()))
        .collect();
    definitions.extend(messages);
    definitions["Manifest"]["dependencies"] = json!({ "run": ["protocol"] });
    definitions.insert(
        "HostMessage".to_owned(),
        json!({ "description": "SoundFader 送給插件的一行", "anyOf": host }),
    );
    definitions.insert(
        "PluginMessage".to_owned(),
        json!({ "description": "插件送給 SoundFader 的一行", "anyOf": plugin }),
    );

    json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": format!("SoundFader 插件協定 {PROTOCOL_VERSION}"),
        "description": "由 sf-plugin-check --schema 產生，不要手動修改。一行訊息要符合這份 schema；plugin.json 要符合 #/definitions/Manifest。",
        "anyOf": [
            { "$ref": "#/definitions/HostMessage" },
            { "$ref": "#/definitions/PluginMessage" },
        ],
        "definitions": definitions,
    })
}

struct Builder {
    generator: SchemaGenerator,
    /// 每種訊息整行的 schema，和型別的定義放在一起
    messages: Map<String, Json>,
}

impl Builder {
    fn schema_of<T: JsonSchema>(&mut self) -> Json {
        self.generator
            .subschema_for::<T>()
            .into_object()
            .into_json()
    }

    fn define(&mut self, name: String, schema: Json) -> Json {
        let reference = json!({ "$ref": format!("#/definitions/{name}") });
        self.messages.insert(name, schema);
        reference
    }

    fn request<R: Request + JsonSchema>(&mut self) -> Json {
        let params = self.schema_of::<R>();
        self.define(
            format!("{}Request", R::METHOD),
            envelope(
                json!({
                    "id": { "type": "integer", "minimum": 0 },
                    "method": { "const": R::METHOD },
                    "params": params,
                }),
                &["id", "method", "params"],
            ),
        )
    }

    fn notification<N: Notification + JsonSchema>(&mut self) -> Json {
        let params = self.schema_of::<N>();
        self.define(
            format!("{}Notification", N::METHOD),
            envelope(
                json!({ "method": { "const": N::METHOD }, "params": params }),
                &["method"],
            ),
        )
    }

    fn reply<R: Request>(&mut self) -> Json
    where
        R::Result: JsonSchema,
    {
        let result = self.schema_of::<R::Result>();
        self.define(
            format!("{}Reply", R::METHOD),
            envelope(
                json!({ "id": { "type": "integer" }, "result": result }),
                &["id", "result"],
            ),
        )
    }
}

fn envelope(properties: Json, required: &[&str]) -> Json {
    let mut schema = json!({ "type": "object", "required": ["jsonrpc"], "properties": properties });
    schema["properties"]["jsonrpc"] = json!({ "const": "2.0" });
    for name in required {
        schema["required"]
            .as_array_mut()
            .expect("上面剛建立的陣列")
            .push(json!(name));
    }
    schema
}

trait IntoJson {
    fn into_json(self) -> Json;
}

impl IntoJson for schemars::schema::SchemaObject {
    fn into_json(self) -> Json {
        serde_json::to_value(self).expect("schema 一定能轉成 JSON")
    }
}
