# 0092 — 移除交通工具题材

- 状态：实施完成；记录两项 Windows 权限相关 Rust 测试失败与未完成的浏览器视觉验收，不将其描述为全绿。
- 目标：在生产分类与三套离线标注页中同步从 active8 移除 `photo_vehicle`。此前已决定移除 `photo_street`，最终 active7 为人像、风光、建筑、静物、动物、植物、抽象。

## 生产分类范围

生产可选题材、自动生成标签和用户可见筛选统一为上述七类；历史 `photo_street` / `photo_vehicle` ID 或 alias 只为旧数据兼容读取，不得再自动生成，也不出现在新的可选分类目录。按项目现有约定分别更新 taxonomy version 与 analysis version，不把两种版本混为一个字段。保留模型权重及其余七类现有阈值不变；不清理数据库、不改旧标签行、不自动重分析、不写原图或图库数据库。

## 三套标注器与迁移

三套离线标注页升级到 schema 4，并兼容 v1–v4 JSON/localStorage 迁移。保持各自既有 dataset/storage key、样本 IDs、图片、manifest、group、split 和进度存储身份不变。`legacy_history` 使用版本化历史数组，每项为 `{schema_version,status,topic_labels,people_count,reviewer_note}`；v3 的旧 `legacy` 对象只作为迁移输入，须无损迁入 history，v4 不再输出旧 `legacy` 对象。vehicle 迁移时追加原 v3 标签快照，不覆盖已有 street 历史。CSV 保留原 legacy summary 列并增加 `legacy_history_json`。包含 `photo_vehicle` 的旧记录须进入待复核状态：保留完整历史/legacy 标签、剩余七类标签、备注及 `people_count`；不转成 `unknown`，不静默丢弃剩余标签，也不自动确认。unknown 仍为独占选项；用户显式重新选择七类题材或 unknown 才完成复核，刷新后迁移结果须保留。

测试覆盖三套标注页的 v1/v2/v3/v4 JSON 和 localStorage、仅 vehicle 与混合 vehicle/现行题材记录、legacy/备注/人数完整保留、复核到 pending 再刷新、unknown 互斥、非法导入原子拒绝，以及旧 key/ID/manifests 不变。不得读写用户桌面导出、recent 批次源快照或历史 baseline 文件。

## active7 历史基线派生复算

0091 的 active8 recent 验证保持不可变，不重命名为 active7，也不覆盖其 GT、raw、summary、candidate 或 report。另建只读派生结果，对原 244 条有效 GT 中含 `photo_vehicle` 的 3 条移出 active7 指标并列为待复核；原来 2 条 uncertain 仍排除，因此最多 241 条可参与 active7 指标。源桌面 JSON 和 run 快照不改。

复算脚本与输出独占新文件：`evaluation-data/recent-validation-2026-10-23-run1/active7-overlay.py`、`evaluation-data/recent-validation-2026-10-23-run1/qa/test_active7_overlay.py`、`evaluation-data/recent-validation-2026-10-23-run1/active7-report.json`、`evaluation-data/recent-validation-2026-10-23-run1/active7-summary.csv`。从既有 raw production9 每样本独立 sigmoid 分数中仅取七个保留题材通道，排除 `photo_street` 与 `photo_vehicle`；不重新推理、不拟合或调阈值。将原有六类冻结候选与现行七类生产门槛只作派生计算；`photo_wildlife` 没有冻结候选。vehicle 三条样本不转为负例或 unknown。结果必须标明这是用户更改 taxonomy 后对同一批次同一 raw 输出的范围复算，不是新的独立验证；unknown GT 仍为 0，不能评估 unknown 误接受。旧 baseline validator 与报告继续对应保存的 production taxonomy/analysis 版本和 source hash，不得为适配新代码而放宽旧验证器或重写旧报告。

## 验收与职责

source 代理独占 Rust/生产 taxonomy；UI 代理独占 TypeScript 与三套标注页/prepare 代码；文档与 active7 overlay 由本计划所有者独占。文档范围包括 `docs/model-evaluation.md`、`docs/photo-evaluation.md`、三批标注 README、0092/handoff 和新 overlay README；不得编辑其他代理的源文件。

用 `test-data/` 中合成 fixture 验证七类 taxonomy/输出/筛选合同、三页 schema4 迁移及 active7 overlay 指标，不把个人照片、桌面 export 或真实 GT 用作测试输入。运行受影响的 Rust 与三页 jsdom 定向检查、overlay 合成 QA、格式检查和 diff check；不以全项目 build 代替这些检查。旧 0091 baseline 的 raw/GT/报告逐字保持不变。完成后记录独立 taxonomy/analysis 版本、七类输出、迁移及派生复算真实结果；工程检查通过不代表模型质量提升。

## 当前执行记录（2026-10-23）

- Rust 分类目录已从 taxonomy v5 更新至 v6，七个 active topic 为人像、风光、建筑、静物、动物、植物（内部 ID `photo_macro`）和抽象。街拍/交通历史 ID 与 alias 仍可读，但合并输出只放行 active scene ID 和 primary；不清理历史行、不自动重分析。七个保留题材的阈值与 margin `0.035` 未改；SigLIP2 Base analysis v4→v5，TinyCLIP v2→v3、SO400M v1→v2、MobileCLIP v1→v2。
- Rust 定向测试 3 项、`cargo test --bins` 6 项、fmt 与 clippy `-D warnings` 通过。`cargo test --all-targets lib` 有 218 通过、2 项失败、1 项 ignored；两项失败（junction/symlink 拒绝检查）在 Windows 以 OS 1314 / Access Denied 单独重现。未提权或弱化测试，因此不能记为全 target 测试通过。
- 0091 active8 历史基线保持 taxonomy v5 / SigLIP2 analysis v4。active7 派生脚本从 244 条 raw 逐项分数中取七个保留题材；排除含 vehicle 的 3 条确认记录待复核及 2 条原 uncertain，得到 241 个独立组。六类有冻结阈值候选 TP/FP/FN=45/10/276，micro P/R=81.82%/14.02%；primary 接受 45、正确 39、错类 6；production 七类现行阈值拒识 241/241。该计算复用同一 raw，不是新推理或独立验证。合成 overlay QA 5/5、source 代理独立逐行复算通过；report/CSV SHA 见 run README。
- 三套标注页已升级 schema 4。N=80/200/246 三份 `verify_annotator.cjs` 的 `node --check` 与 jsdom 测试通过，覆盖 v1–v4/storage 迁移、两个退役标签的 history、显式复核、active7、unknown 互斥、CSV 和 round-trip。三个 `prepare.py` 只做 AST 与七类 `TOPICS` 静态检查，未执行素材准备。public `SAMPLES` 与 manifest 的 ID、顺序、相对路径、尺寸、SHA 逐项一致；holdout 80/80 隔离，dataset ID、storage key 不变。六个 template/public style block 保持逐字节一致（共同 SHA 前缀 `b2f7e5d4`）。
- 前端 lint、typecheck、19 个 Vitest suites / 178 tests、build 通过。第一次 Vitest 并发运行因 Windows 临时目录重命名 EPERM 失败；将 `TEMP`/`TMP` 指向项目 `test-data/` 的测试专用目录并串行重跑后全套通过，没有隐藏首次失败。TS/CJS Prettier 检查通过；六个 HTML 文件在保留 CSS style block 与注入的 `SAMPLES` 语句逐字节不变后，对其余结构做 Prettier 检查通过。直接对完整 HTML 做 Prettier check 仍会报告这些受保护片段的格式差异，因此未宣称完整 HTML 原文格式检查通过。
- active7 overlay 使用 `test-data/` 中合成 fixture，QA 5/5，AST 与输出 SHA 检查通过，source 代理独立逐行复算通过。Python Black 检查未完成；未因此修改或弱化行为测试。旧 0091 report/raw/CSV/GT 快照 SHA 保持不变。
- 未完成真实浏览器页面/视觉验收：既有 `fil[本机绝对路径已省略]
