# 0096 — 四类题材与确定性“其他”

- 状态：实现和定向验收已完成。Rust all-targets library suite 有两项可复现的 Windows junction/symlink 权限环境失败；因此不宣称全套测试全绿。未做 native 启动、真实浏览器视觉或模型复评估。
- 日期：2026-10-23

## 目标与产品边界

生产主分类保持 scalar ID 契约。active 题材为人像 photo_portrait、风光 photo_landscape、动物 photo_wildlife、静物特写 photo_still_life；photo_other 是有效的“其他（含抽象）”主类 catalog ID 和确定性 fallback。组织目录继续使用 effective ID 作为目录 token，即 `photo_other`；中文名称只用于界面/catalog 显示，并沿用现有预览与安全流程。数据库不新增多值 primary 契约，不删除或重写历史 canonical ID。植物 photo_macro、建筑 photo_architecture、抽象 photo_abstract 等历史 ID 继续可读。

后端保留原七类 prompt 文本与顺序，不改 prompt bank、既有阈值或 margin；只有四个 active 题材参与竞争。photo_other 不进入 prompt，不伪造 SemanticLabelResult、similarity、confidence 或分数。成功且启用的自动分析完成后，若四类都没有 active primary，effective scalar 为 photo_other。未分析、运行中、失败或 disabled 的自动任务仍没有 primary，不能映射为 other。photo_other 的 catalog primary descriptor 可供手动选择和筛选，但不能因此为每张资源创建合成语义结果。

用户手动选择 photo_other 是合法值，不受分析状态限制。旧 manual primary 若为已退役类，读取时 effective primary 映射为 photo_other，source 仍为 manual，原存储值及原 canonical label 保留；不得迁移或删除 manual 数据。旧 completed、当前 fingerprint 且模型/版本兼容（包括 v6） 的自动分类记录可只读投影到新 active 集；升级分析版本到 v7 也不能隐藏或清空其历史分类，不得因此强制重分析。

详情、网格、筛选、计数、分组、搜索摘要、组织预览与导出必须使用一致的 effective scalar 投影。有效 `photo_other` 按普通 effective ID 进入现有组织预览/安全流程，不触发 missing fallback；真正无分类值仍按既有 missing fallback 处理，不得由前端根据 null、错误或空标签补成 other。

离线标注器继续保留原有多标签真值能力。本轮 schema 5 迁移仅针对最新 recent 批次：活动 truth 为四类及 photo_other；旧标签通过历史快照保留。迁移 confirmed 记录时，如果旧 topic_labels 命中四类中的任一项，就保留全部命中的四类标签，并让 photo_other 与四类互斥；只有已确认旧记录不含四类命中、且原标签为已退役题材/旧抽象/unknown 时，派生 confirmed photo_other。原来已经确认 photo_other 的记录保持不变。pending、uncertain 和空白记录保留原状态，不派生 other，不把“未标注”当作其他。手动标注 photo_other 合法。

本轮不修改原图、原始导出 JSON、任何现有 labels 文件、source437 标注和原 split/JSON、冻结 evaluation-data、旧评估报告、用户数据库、依赖或架构；不新建 437 条 GT 派生 manifest，也不生成新模型报告。确需后续简化该评估集时，另建带 original_labels 的派生 manifest，并将其纳入独立批准任务。

## 标注入口范围与只读盘点

三套现存离线标注器的跟踪模板、生成器和 verifier 均仍为 schema 4、七题材多选，并以各自 dataset ID 隔离 localStorage：

- test-data/topic-calibration-2026-10-22：120 张探索集，80 calibration / 40 holdout，已有历史报告。
- test-data/topic-calibration-2026-10-23-extra：280 张补充集，200 calibration / 80 holdout，已用于历史校准与后续报告。
- test-data/topic-calibration-2026-10-23-recent：最新 246 张批次，README 指向 public/index.html 作为继续标注入口，使用独立 dataset ID 和 storage key。

本轮只升级 2026-10-23-recent 为当前维护入口：更新其 README、index.html.template、prepare.py、verify_annotator.cjs、qa 合成样例，以及由该生成器产生的 public/index.html。2026-10-22 与 2026-10-23-extra 页面、模板、脚本、标签/导出/private 文件均保持只读，不批量升级旧批次。三批 ignored labels 目录只检查过文件名和元数据，未读标注内容；后续实现和测试不得打开或覆盖真实标签文件。保留 recent 原 dataset ID / localStorage key，确保现有本地进度在用户打开新页面时可迁移恢复。

## 历史数据兼容与 schema 5 迁移

1. v1–v4 JSON 与现有 recent localStorage 均须通过版本化校验后再迁移到 schema 5；JSON 导入必须全量校验、原子提交，跨 dataset、重复 ID、非法标签和非法状态不能部分改写进度。新的 JSON 导出可使用 schema 5；已有导出 JSON 文件不得被覆盖或改写。
2. 对每条需投影的旧记录，history snapshot 保留来源 schema version、完整原 topic_labels、status、people_count、reviewer_note 和 review_required。保留数据不可用新活动标签替代。重复加载/迁移不能重复追加同一快照。
3. 如果旧 confirmed 多选含一个或多个 active4，迁移后的 topic_labels 仅含全部 active4 命中，不保留 photo_other。若没有 active4 且旧记录 confirmed 为退役题材、photo_abstract 或 unknown，则活动标签为 photo_other；旧版独立 `status="unknown"` 也按此规则投影，除非它带待复核标记。已有 schema 5 photo_other 保持。其它未确认/空白记录不派生 other。
4. pending、uncertain 和 review_required 状态与复核要求均不因迁移而清除；已有 history 与必要的源记录快照保留，但不能因此变为 confirmed other。旧版 `status="unknown"` 且 `review_required=true` 映射为 uncertain 并保留复核标记。新页面 JSON 导入/导出往返需保留状态、活动标签、历史 labels、人像人数、备注和复核标记。
5. people_count 仍是人像条件元数据。人像被保留时当前值应无损保留；若新 schema 约束非人像记录不得携带 people_count，则来源值必须留在 history，不得静默丢弃。

## 实施顺序与 agent 文件所有权

- Root：批准 active taxonomy、fallback / manual projection、v7 旧记录兼容和本计划；负责协调与最终验收。
- Frontend agent：只拥有 src/**。维持 scalar primary 和有效值优先级；所有展示 surface 读取后端 effective 值，不把 null、失败或缺失分类兜底为 photo_other；保留历史 ID 可读名称，不把 photo_abstract canonicalize 为 photo_other。
- Backend agent：只拥有 src-tauri/**。保留 7 prompt 文本和顺序，仅 active4 竞争既有阈值/margin；实现 photo_other 的成功分析 fallback、manual retired 的 effective 映射和所有查询/IPC surface 的一致只读 projection；不新建每资源的 semantic result 或 similarity。
- 文档与标注器负责人（本计划作者）：独占 docs/** 本轮更新；批准后独占 recent 批次 README、模板、prepare.py、verifier、qa 和生成的 public page。不得改 production code、旧 22/extra 批次、labels/private、evaluation-data、原图或报告。
- Frontend / backend agent 不编辑本计划、handoff/model/photo 文档或 recent 标注器文件。任何共享 contract 由 root 顺序协调，禁止并行改同一文件。

实施顺序为：root 审批此计划和共享契约 → frontend/backend 与 recent schema5 按上述边界实现 → 定向及合成 QA → 文档更新 → root 检查统一 diff 和受影响消费者。计划批准之前，各 owner 不开始可执行代码修改。

## 验证计划

- 标注器合成 QA：四类多选优先级和 photo_other 互斥；旧植物/建筑/抽象/退役类或 confirmed unknown 的派生；existing confirmed other；pending、uncertain、empty 和 review-required 保持且不派生 other；人像人数、备注和历史快照完整；schema 1–4 JSON/localStorage 恢复与 schema 5 round-trip；重复迁移防重复 history；错误 JSON 原子拒绝；CSV history 可读。只使用独立合成样本，不运行照片准备，不访问真实标签/图片。
- 后端定向测试：active4 使用原 prompt bank 顺序及现有阈值/margin；photo_other 不产生 prompt、相似度或 SemanticLabelResult；成功 enabled completed 无 active primary 自动映射 other；pending/running/failed/disabled 不映射；manual other 在任意分析状态合法；退役 manual effective 映射 other 而 source 和原 stored ID 保留；兼容 v6/当前 fingerprint 的 completed 记录可只读投影；统一 detail/grid/filter/count/group/export/organization 投影；v7 不隐藏旧分类且不触发重分析。
- 前端测试：active catalog 暴露 4 类加 photo_other；历史 ID 有稳定可读 label 且 canonical 不变；各消费者一致使用 scalar effective primary；null、失败或未分析仍按缺失分类显示。
- 文档格式和 git diff --check。行为改变依据跨 Rust/IPC/前端和 annotation schema 的风险，运行上述定向测试及受影响前端测试；如果共享消费者或接口影响无法隔离，按项目 risk matrix 扩大静态检查与测试。真实浏览器视觉只有在支持的页面来源下验证，不绕过 fil[本机绝对路径已省略]
- 最终复核 git status/diff，确认原图、三批 labels/export、旧页面、source437/split/JSON、evaluation-data 和历史报告均未改；如有检查未运行，handoff 与最终报告明确写出。

## 文档更新范围

实现完成后更新 docs/HANDOFF.md、docs/handoff/2026-10-22.md、docs/model-evaluation.md 和 docs/photo-evaluation.md，说明 active4 + photo_other scalar fallback、manual/history 兼容和 schema 5 recent 标注入口，并明确旧报告及评估数据仍是原有 taxonomy 下的冻结证据。旧指标保持原文字/分母，不重新解释为新 taxonomy 结果。

## 实施记录（recent 标注器）

- `topic-calibration-2026-10-23-recent` 已升级为 schema 5，保留原 dataset ID / storage key；活动按钮为人像、风光、动物、静物特写、其他（含抽象）。其他与四类互斥；四类可多选。
- v1–v4 JSON/localStorage 导入均先完整校验。confirmed 历史标签按四类优先投影；退役类、建筑、植物、抽象及旧版 unknown 确认记录映射为 photo_other，旧原始字段进入 legacy_history。pending / uncertain / review_required 未自动确认；旧独立 unknown 在无复核标记时才确认 photo_other。v5 导出和重复打开不重复迁移。
- public/index.html 仅根据原 public manifest 与模板重新生成；验证器和 qa 页面使用合成 inline SVG。未运行素材准备，未读取或写入 labels、private、图片或其它批次。22 public 83 文件 / 1,929,630 bytes、extra public 202 文件 / 11,880,159 bytes 与基线计数及大小一致；两旧模板大小与时间戳也一致。recent public 为 248 文件，除 index.html 外的 manifest/thumb 247 文件共 16,971,698 bytes；recent `labels/initial.json` 仍为 39,225 bytes，mtime ticks `639282958275072208` 与基线相同。唯一预期 public 输出变化是 index.html。
- `node test-data/topic-calibration-2026-10-23-recent/verify_annotator.cjs` 通过，覆盖 v1–v4、unknown 独立 status、历史/人数/备注保存、pending/uncertain/review 保留、v5 round-trip、同 storage key 迁移、原子拒绝、CSV、manifest/page 行对齐和 storage 拒绝下导出。prepare.py AST 语法检查与所改 docs/README/verifier/template/public/QA Prettier 检查通过。`black --check prepare.py` 报告整个历史生成脚本需要格式化；未运行 broad rewrite，避免触及本次题材改动范围以外的脚本。未运行素材准备、真实浏览器视觉或模型复评估。

## 最终生产验证记录（root，2026-10-23）

- Rust `fmt --check`、`clippy --no-default-features --all-targets -- -D warnings` 与最终 `git diff --check` 通过。topics 定向测试 7/7、classify 5/5、semantic 19 passed / 4 ignored；active4/fallback/manual/v6 兼容及真实 `organization::build_plan` 测试通过。组织计划验证兼容 v6 退役分类使用 `photo_other` 目录 token 且不附加 `semantic_missing`；pending 真正无分类仍走 `Block/semantic_missing`。
- 最终 Rust all-targets library suite（含 default）为 225 passed / 2 environment failures / 4 ignored。两个失败分别在 Windows junction（Access Denied）和 symlink（OS error 1314）安全测试中单独复现；未提权、未弱化测试。故不能称全套 Rust 测试全绿。
- 前端 19 个 Vitest 文件 / 182 项测试、typecheck、lint、production build、改动文件格式检查通过；静态审读 helpers、Sidebar、DetailPanel 与 root 最终 projection review 通过。全仓格式检查仍报告 16 个不属于本轮范围的历史/冻结文件，本轮未修改这些文件。
- 未进行 native 桌面启动、真实浏览器视觉验收、模型重评分/评估或素材准备；未访问真实标签内容或个人照片。冻结评估数据和旧报告保持原 taxonomy 下的证据。
