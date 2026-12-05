# 0088 — 从离线校准标注中移除街拍题材

- 状态：schema 3 与 active 八类已实现；两批定向 jsdom、manifest、静态与格式检查通过；浏览器视觉未验证
- 日期：2026-10-23

## 决策与范围

按用户最新决定，两个离线标注器的 active 题材由九个改为八个，移除 `photo_street`。`unknown` 是八类以外的独占拒识状态，不计作八类之一。此决定覆盖 0085/0086 中离线标注器继续提供九题材的旧方向。

本次只改两套标注器及其兼容规则。生产九题材 taxonomy、单一 `primary`、数据库内容、筛选和阈值继续保留，不代表生产已切换八类或校准已完成。未来正式采用八类校准结果时，须另行同步 evaluator 与 taxonomy 版本。

两批现有素材保持原样：旧集 120 张及新集 280 张的图片、manifest、calibration/holdout split 和近重复分组均不变；不重抽样、不推理、不写数据库。

## 迁移与真值保护

- schema 升为 3；兼容既有 v1/v2 JSON 和 localStorage，并保留各批当前的 `datasetId` 与 `storageKey`。
- 不含 `photo_street` 的旧记录保留现有标签、状态、人像人数和备注语义。首次迁移含 `photo_street` 的单选或混合记录时，设为 `uncertain` 并标记 `review_required=true`，完整保留原标签、人数、备注及 legacy 数据；不得将街拍转成 `unknown`，不得静默删除或继续算作 confirmed 真值。
- 对需复核记录，用户可显式恢复为待标注：此时允许 `status=pending`，同时保留 `review_required=true`、legacy 和备注，`active` 标签及人数必须为空，仍不是真值。只有用户显式选择现行题材或 `unknown` 才完成复核、清除 flag 并确认为真值。`pending` / `uncertain` 不进入正负例或校准评估。

## 验收

- 定向 jsdom 覆盖 schema 3 导入/本地迁移：v1/v2 不含街拍的记录兼容；含街拍记录转待复核并完整保留 legacy 标签、人数和备注；显式重选后才确认。
- 覆盖非法标签、混合/不兼容 JSON 的原子拒绝，保证数据状态不被部分改写；静态检查两个标注器 active 集合都恰为八类且 `unknown` 独占。
- 验证两批标注器样本数分别仍为 N=80 与 N=200，公开 manifest、图片、holdout 和分组不变；不做全量重新哈希以外的素材读取、不访问源照片。
- 记录浏览器视觉未验证：CUA 已知拒绝 `fil[本机绝对路径已省略]

## 当前实现与验证（2026-10-23）

- 两个标注器已改为 schema 3 / active 八类，移除 `photo_street`；`unknown` 仍是独占的八类外状态。生产题材 taxonomy、primary、数据库、筛选和阈值仍为原九类，本次没有做生产切换或模型校准。
- 独立静态复核确认两套 template/public 与两套 prepare 使用相同八类 active 集合，旧九类仅留作 legacy 兼容；schema 3 迁移、状态、人数、备注、CSV、四互斥计数和 storage 错误下保留 key 均通过复核。四份 public manifest 的 SHA/ID/count 与基线一致，旧 prepare 合同已同步完成。
- 最终格式检查通过：两套 HTML template 使用显式 HTML parser 检查；两批 public HTML、test、QA 与 README 的 Prettier 检查通过。首次纯格式差异写回后复查通过，未因格式调整重跑 Node；此前 Python AST、两套 Node、静态合同及两目录 diffcheck 均通过。
- N=80 与 N=200 定向 jsdom 测试通过，覆盖含街拍单选/混合 legacy 迁移、旧标签/人数/特殊备注保留、v1/v2/v3 JSON 与 localStorage 兼容、非街拍记录原样迁移、unknown 互斥、非法 JSON 原子拒绝、CSV 审计，以及 review→pending→v3 重载。复核后 pending 仍为非真值；只有显式选 active 题材或 unknown 才确认。review→pending 情形计为已处理 0，四个互斥状态桶的计数合计 N 且无负值。
- 旧 manifest 80+40 行、新 manifest 200+80 行；匿名 ID 和文件 SHA 与基线一致。没有操作照片、private 数据、用户数据库、源目录或浏览器；两批图片、分组和 split 未改。
- 真实浏览器视觉按既知 `fil[本机绝对路径已省略]
