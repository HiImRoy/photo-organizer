# 题材人工校准样本（探索批次）

本地离线标注入口：`public/index.html`。页面只显示80张 calibration 样本；holdout 图片放在 `holdout/`，其清单单独放在根目录 `holdout-manifest.csv`，标注器不会载入它们。双击 index.html 可从 file:// 打开。页面没有模型建议或分数；浏览器若不允许 file:// 的 localStorage，请导出 JSON，并用“导入并继续”恢复；CSV仅供导出查看，不支持导入。

## 标注规则

七个当前题材可多选；再次点击已选题材可取消。取消最后一个题材后，样本回到 pending，不会保存成空的 confirmed 集合。“确认不属于七类”表示 confirmed unknown，且与任一具体题材互斥。`photo_abstract` 是具体题材，不等于 unknown。街拍与交通工具已退出 active 类别。uncertain 与 pending 都不作为真值；只有 confirmed 的具体题材集合或 confirmed unknown 才进入评估。仅当 confirmed 集合包含“人像”时显示可选人数：单人、多人、人数未知；移除人像后人数会清空。不要为了凑类别或人数猜标签。

JSON v1–v4 和同一 dataset key 下的本地进度会迁移到 schema 4。旧记录先按来源版本验证；不含 retired 题材的标注保留现行状态和剩余题材。含 `photo_street` 或 `photo_vehicle`（单独或混合）的记录会标记待复核；原状态、完整题材集合、人数和备注作为版本化历史写入 `legacy_history`，每项包含 `schema_version`、`status`、`topic_labels`、`people_count` 和 `reviewer_note`。v3 的旧 `legacy` 对象只作为迁移输入并无损归入 history；schema 4 不再导出旧 `legacy` 对象。页面提示用户按当前七类重新确认。暂存为 pending 或 uncertain 不会清除待复核标记；明确选择现行题材或 unknown 才完成复核。复核后的历史信息继续保留为审计记录。

首批共120张、每个去重组只取一个代表：80张 calibration，40张 holdout。它是探索/标注批次，不保证覆盖七类，也不保证满足校准或最终验收要求；不能据此断言现有40张 holdout足以覆盖评测门槛。多标签题材可以重叠；工具最低门槛仍是每个题材在 calibration 和 holdout 两侧各自有至少8个独立近重复组正例及8个独立近重复组负例。满足数量门槛本身不保证校准质量或最终验收充分性；不足时应标记为 insufficient 并补充新的独立组。不能沿用旧的“九类单选至少72张”总量推导，也不能靠改阈值补足样本。pending、uncertain 和待复核记录不计入正负例。

## 标注文件

JSON 导出使用 `schemaVersion: 4`。每条记录以 `topic_labels: string[]` 保存七个 active 题材；confirmed unknown 使用 `topic_labels: ["unknown"]`，且不与具体题材并存。pending 和 uncertain 的活动题材数组为空。已退役题材只作为历史审计保存在 `legacy_history`，未复核记录不会作为评估真值。v1–v4 JSON 与 localStorage 均可兼容迁移，v1 本地进度即使没有 `schemaVersion` 也会读取。dataset ID 和 localStorage key 保持不变。

CSV 导出包含活动 `topic_labels`、`review_required`、历史标签/人数/状态/版本和备注；保留旧 legacy summary 列并增加 `legacy_history_json`。多个题材按页面顺序用 `+` 连接；CSV 仅用于查看或分析，不能导回标注器。`public/calibration-labels.csv` 是保持80个样本 ID 的空白模板，列已与 schema 4 合同同步。

只用 calibration 选择并冻结 fit 阈值。现有 semantic-evaluate --calibrate 会对输入全集拟合，因此绝不能对 holdout 运行 --calibrate；冻结 fit 参数后，才可单独用固定参数复算 holdout。此批没有运行模型、训练模型或调整阈值。

## 来源与输入合同

样本来自本地验收 profile 中唯一 ready library 的1001项成功 SigLIP2 v4语义记录。只接受 grid-640-v1、状态 ready 且缓存 source_modified_at/source_size 与数据库资产记录一致的缩略图。1001张缓存图均验证为有效JPEG，最大边不超过640；未读取、访问或回退到原图。每张输出 JPEG 与对应应用缓存逐字节相同，文件名保留 -grid-640-v1.jpg。manifest只有匿名ID、相对图片路径、尺寸、字节数、SHA-256与校验状态，不含资产ID、源文件名或原图路径。asset ID和缓存路径只在被忽略的 private/source-map.csv。

精确重复以缓存JPEG字节的SHA-256一致确定；assets.fingerprint 只作为私有来源提示。近重复分组使用有界缓存缩略图的64位dHash（9×8灰度，Hamming距离≤5）；dHash只用于避免fit/holdout泄漏以及每组取一个代表，不作为真值，不删除同组成员。1001张分为975组，最大组3张；13组包含完全相同的缓存JPEG。120张来自120个不同组，其他同组成员记录在私有映射并排除。公开reference正例未匹配、未混入。

固定seed为 topic-calibration-2026-10-22-v1。选择时用缓存中已有的题材候选分数、主体/场景提示、方向、亮度、对比度、饱和度和确定性背景抽样作多样化分层；这些提示只用于内部抽样，不代表真值，也不会显示在标注页。按 SHA256(seed + "|split|" + 组摘要) 排序，前80组为calibration，后40组为holdout；同组不跨split。

后续评分必须复用现有Rust semantic-evaluate / preprocess_open_clip_images 的SigLIP缩放与单次归一化合同。本批没有生成224输入、裁剪、滤镜或再次归一化副本。目录内 .gitignore 默认忽略本目录所有样本、manifest、映射、标注及生成器文件，只保留此说明和ignore规则。prepare.py 是本地忽略的生成器；本次生成后未运行模型。
