# 配置与运维

安装完成后，可以按下面的说明配置主机、工作流、输出根目录和日志。内置默认值见仓库中的 [sim/config.toml](../../sim/config.toml)，主机列表示例见 [sim/env.toml](../../sim/env.toml)。

## 配置来源与优先级

配置按以下优先级生效：

1. 路径环境变量 `STELLATLAS_*`：设置后覆盖 `config.toml` 中 `[paths]` 的值或主配置自身的位置。
2. 主配置 `config.toml`：覆盖内置默认值。
3. 内置默认值：未在 `config.toml` 中修改的配置项都使用这一层。

主配置文件位于 `STELLATLAS_CONFIG_PATH`、`XDG_CONFIG_HOME` 或 `$HOME/.config` 下的 `comfyui-workflow-mcp/config.toml`（按顺序取第一个非空值）；文件不存在时直接使用内置默认值。

## 默认路径与环境变量

`[paths]` 的默认值以 `sim/config.toml` 为准，默认使用 XDG 目录。

设置以下环境变量时，变量值表示一个基础目录，对应路径会改为该基础目录下的 `comfyui-workflow-mcp` 子目录：

- `STELLATLAS_CONFIG_PATH`：主配置 `config.toml`。
- `STELLATLAS_SHARE_PATH`：主机列表 `env.toml` 和工作流目录 `workflows`。
- `STELLATLAS_CACHE_PATH`：输出根目录 `output`。
- `STELLATLAS_STATE_PATH`：日志目录 `logs`。

## 主配置 `config.toml`

`config.toml` 存在时只需要写想修改的项，其余部分沿用内置默认值；嵌套配置会按层合并。路径值支持：

- `${变量名}` 和 `${变量名:-默认值}`。
- `~/` 开头的路径。
- 相对路径：相对于声明该配置项的 `config.toml` 所在目录解析。

如果 `${变量名}` 未定义且没有提供 `:-默认值`，或者出现未知配置项、类型错误，程序会直接报错。

```toml
log_level = "info" # trace / debug / info / warn / error

[paths]
env_file = "~/.local/share/comfyui-workflow-mcp/env.toml"
logs_dir = "~/.local/state/comfyui-workflow-mcp/logs"
output_dir = "~/.cache/comfyui-workflow-mcp/output"
workflows_dir = "~/.local/share/comfyui-workflow-mcp/workflows"

[timings]
timeout_seconds = 300
poll_interval_ms = 1000
```

- `timeout_seconds` 是一次运行的总时限，覆盖上传、提交、轮询和下载。本次 `run` 的 `timeout_seconds` 可以覆盖它，但值必须是大于 0 且不超过系统计时器可表示范围的整数；过大的值会被拒绝。
- `poll_interval_ms` 是轮询 ComfyUI 执行状态的间隔（毫秒）。
- `[descriptions]` 用来定制展示给 agent 的工具说明、参数说明和下一步提示；`[messages]` 用来定制校验和运行错误的文案模板。完整键名以 `sim/config.toml` 为准。
- 配置、主机列表和工作流会在每次工具调用时重新读取。`log_level` 和 `paths.logs_dir` 只在程序启动时生效，修改后需要重启。

## 主机列表 `env.toml`

没有 `env.toml` 时，默认只有一个名为 `local` 的主机，地址是 `http://127.0.0.1:8188`。一旦创建了 `env.toml`，程序就只使用文件里的主机，不会自动附加内置的 `local`。

```toml
[[hosts]]
name = "local"
description = "Local ComfyUI"
base_url = "http://127.0.0.1:8188"
```

- `name` 用作目录名，必须是单个路径名称且不能与已有主机重复。名称不能为空、`.`、`..`，不能包含 `/`、NUL 或控制字符，不能有首尾空白，也不能超过 255 字节。
- `description` 必填，会显示在 `list_hosts` 的结果里。
- `base_url` 只支持 `http` 或 `https`，不能带 `?query` 或 `#fragment`。它可以带路径前缀；末尾无论有没有 `/`，都会规范化为只保留一个结尾 `/`。
- 三个字段都必填。未知字段会报错，主机名区分大小写。

## 工作流

工作流按主机分目录存放，每个工作流由一对同名文件组成：

```text
<workflows_dir>/<host>/<workflow_name>.json   # ComfyUI API 格式的工作流 JSON
<workflows_dir>/<host>/<workflow_name>.toml   # 描述和参数配置
```

`<workflow_name>.json` 需要是 ComfyUI API 格式的工作流 JSON。网页端的「导出（API）」可以得到这种格式；拿到 JSON 后，再补一份同名 `.toml` 来声明描述和参数。

下面是一个 `.toml` 的最小示例，节点 ID 和字段名需要替换成实际工作流中的值：

```toml
description = "Text to image"

[params.prompt]
description = "Positive prompt"
target = ["6", "inputs", "text"]
type = "string"

[params.seed]
description = "Seed"
target = ["3", "inputs", "seed"]
type = "integer"
default = "random"
range = [0, 9007199254740991]
```

- 顶层必须有非空的 `description`；参数通过 `[params.<name>]` 声明。
- `target` 精确指向工作流 JSON 中某个可填写的值；`type` 可取 `string`、`integer`、`float`、`boolean` 或 `file`。
- 没有 `default` 且不是 `default = "random"` 的参数是必填项。`default = "random"` 需要配合 `range`（数值）或 `enum`（字符串）；调用方省略该参数时，每次都会重新随机。
- `file` 参数可以写 `default = ""`：省略该参数时不上传文件，也不会改写工作流 JSON 中对应字段的现有值。它通常配合 `when = "default"` 的 hook 使用，用来删除字段或调整连线、开关。
- `hook` 使用可选的 `[[params.<name>.hook]]` 表，要求该参数声明 `default`；`when` 只支持 `"default"`，表示参数省略时触发。每条 hook 至少要包含 `remove` 或 `set` 之一：`remove` 的每一项是由路径段组成的数组，表示一条要删除的路径；`set` 的每一项是 `{ target = [...], value = <标量> }`。
- hook 的所有路径都必须存在于原始工作流 JSON 中。hook 不能触碰任何参数的 `target`，也不能修改它们的上级路径；同一 hook 内，`set` 的路径不能与 `remove` 路径相同或位于其下。
- 两个文件必须成对出现。写错的工作流会记录到日志并从可用列表中跳过，不会影响其他工作流。

## 可复用参数 `recipe_file`

`run` 可以传入一个可选的 JSON 文件 `recipe_file`，用于保存常用参数，避免每次都重复填写。

### 合并规则

- 显式 `run` 参数优先于 recipe 中的同名字段；`timeout_seconds` 和 `output_path` 在显式参数和 recipe 中都没有提供时，使用配置默认值。
- 对于 `params`，如果两边都是对象则递归合并，数组和标量由显式参数整体替换。合并完成后，再按工作流定义校验参数。

### 文件格式

允许的顶层字段只有以下这些，且都可以省略；合并后仍必须从 recipe 或显式参数中得到 `host_name` 和 `workflow_name`：

- `host_name`、`workflow_name`：目标主机和工作流名称。
- `params`：传给工作流的参数对象。
- `output_path`：本次运行的输出根目录，规则同 `run` 的 `output_path` 参数。
- `timeout_seconds`：本次运行的总超时秒数，规则同 `run` 的 `timeout_seconds` 参数。

`recipe_file` 本身必须满足：

- 路径必须是绝对路径或以 `~/` 开头。
- 文件必须是 UTF-8 编码的 JSON 对象、普通文件，且不超过 1 MiB。
- 不允许未知字段或嵌套的 `recipe_file`；顶层字段显式写 `null` 会按类型错误处理。

### 复用上次运行

每次运行创建的目录里都会有一个 `recipe.json`，记录本次有效输入。把它的路径作为 `recipe_file` 传入，再只写需要变化的参数即可：

- `recipe.json` 不记录工作流默认值、随机值（如 seed）、hook 修改结果或上传后的文件名；这些内容在 `workflow.json` 中。需要固定随机 seed 时，请在 recipe 或显式参数里写入整数 seed。
- 明确写出的键算作已提供，缺失的键保持缺失，继续交给工作流 manifest 的默认值、随机值或 hook 处理。要停止提供某个键，请使用不包含该键的 recipe，或者不传 `recipe_file`、直接传显式参数；没有删除标记。
- 本地文件路径仍然是服务器本地路径，下次运行必须仍然存在；文件内容变化会重新上传。

## 运行产物

通过参数校验和本地文件准备后，服务器会创建运行目录。无论是否使用 `recipe_file`，都会把本次有效输入写入运行目录的 `recipe.json`，包括 `host_name`、`workflow_name`、合并后的 `params`（本地文件保留原路径，不记录上传后的文件名）、实际生效的 `output_path` 根目录和 `timeout_seconds`。

运行目录结构如下：

```text
<output_root>/<host>/<workflow>/<UTC YYYYMMDD-HHMMSS>[-2|-3|...]
```

同一秒内发生多次运行时，会追加 `-2`、`-3` 等后缀。运行目录通常包含：

- `recipe.json`：本次有效输入的快照；
- `workflow.json`：解析后的 ComfyUI 提交内容，包含默认值、随机值、hook 修改结果和上传后的文件名；
- 输出文件：按顺序命名为 `0.<ext>`、`1.<ext>` 等。下载失败的文件会被删除，不保留半成品。

运行产物不会自动清理，请按需归档或删除。

## 工具返回格式

所有工具都通过 `structuredContent` 返回同一个 JSON 对象，并在 `content[0].text` 中返回对应的紧凑 JSON。成功与失败由 `isError` 区分。失败时 `errors: string[]` 非空，参数反序列化失败也使用同一结构。

三个查询类工具的成功结果分别是：

- `list_hosts`：`{ "hosts": [...], "hint": "..." }`。
- `list_workflows`：`{ "host": "...", "workflows": [...], "hint": "..." }`。
- `get_workflow_params`：顶层为“参数名到参数 schema”的映射。

`run` 成功时返回 `structuredContent: { "output_dir": "...", "files": [...] }`，其中 `files` 是运行目录中实际存在的文件名，`recipe.json` 和 `workflow.json` 排在前面，其余按名称排序。

`run` 失败时会设置 `isError: true` 并包含 `errors`。如果运行目录已经创建，还会返回实际的 `output_dir`；目录中已有文件时也会返回 `files`，没有文件时省略该字段。参数校验或本地文件准备失败时不会创建运行目录。

## 日志与排障

- stdout 只输出 MCP 协议消息。日志同时写入 stderr 和 `<logs_dir>/server.log`，不包含终端颜色控制符。
- 启动时会记录配置、主机和工作流扫描结果；运行中会记录提交、完成、下载文件和运行目录。工作流在加载或校验失败时，会带上文件名和行号写入日志。
- 日志目录无法打开时，会退化为只写 stderr。启动时会检查输出根目录（`paths.output_dir`）是否可写，不可写则退出。
- 排查问题时，请优先查看 stderr 或 `<logs_dir>/server.log`。日志文件采用追加方式写入，不会自动轮转；长期运行时可以配合系统日志轮转。
