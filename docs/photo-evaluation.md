# 真实摄影语义评估

## 安全与数据许可

摄影质量评估只读取操作者明确授权并放入仓库根目录 `evaluation-data/` 的本地图片或应用自有缓存。该目录被 `.gitignore` 排除，不得提交、打包或上传。只可使用已取得评估授权的素材；仓库不附带、也不会自动下载任何摄影数据集。2026-10-23 这轮用户已明确授权使用其本地编辑照片对应的受限缓存和桌面真值导出；评估仅在本地进行，不读取、解码或复制原图，也不写用户图库数据库。

评估报告默认写入同样被忽略的 `benchmark-output/photo-evaluation.json`，不会写入图片目录，并以 `create_new` 模式拒绝覆盖已有报告。工具不会修改 EXIF/XMP、移动、重命名或删除评估图片。

## 0096 当前题材合同与历史评估边界

产品题材合同已收敛为 scalar active 类 `photo_portrait`、`photo_landscape`、`photo_wildlife`、`photo_still_life`（显示“静物特写”），以及确定性 fallback `photo_other`（“其他（含抽象）”）。成功、启用且完成的自动分析在四类没有 active primary 时才可得到 effective primary `photo_other`；未分析、pending/running、failed 和 disabled 状态仍无 primary。手动选择 photo_other 合法，旧 manual 退役类保留 source 和原 canonical 值，仅 effective scalar 投影为 photo_other。photo_other 不进入模型 prompt、不产生 similarity/confidence/合成语义结果。完整合同与迁移范围见 [0096 计划](plans/0096-topic-simplification.md)。

0089–0095 的评估样本、GT、split、raw scores、报告与历史分母保持原状。各节仍按当时使用的 active8/active7/v6 taxonomy 描述，不代表四类+other 的新指标。0097 在隔离的 ignored run 中另建简化 GT 副本和固定 437-row manifest，并复用旧 A bank 分数做一次 topic-only 规则回放；它不覆写或重新解释此前报告，也没有把 `unknown` 拒识统计回填成 photo_other 指标。最新 recent 标注页的 schema 5 迁移入口只用于继续标注，不代表源评估标签被批量改写。

## 0097 四类题材与确定性 other 的历史规则回放

0097 保留 446 条 annotation-derived 历史副本（442 confirmed、4 uncertain），5 条 vehicle 排除项仍留在副本但不进入评估；固定评估只覆盖旧 437 条、306 fit / 131 已研究 holdout。没有新标注或推理。按现行 active4 阈值与 margin 回放时 437/437 都拒识到确定性 `photo_other`，四类逐类 recall 为 0，图片级 any-hit 为 0/407。真实 other 为 30 张；fallback agreement 30/437=6.9%，true-other fallback coverage 30/30=100%，这不是模型准确率。该 raw 缺少 portrait subject/crop gate 输入，结果是 topic-only 内部回归，不是盲测或完整 v7 链路验证。详细分母、指标、SHA 和 QA 见 [0097 run README](../evaluation-data/simplified-topics-2026-10-23-run1/README.md)、[报告](../evaluation-data/simplified-topics-2026-10-23-run1/report/summary.md) 与 [计划](plans/0097-simplified-topic-validation.md)。

## 目录约定

每个顶层目录名使用稳定英文标签 ID。多标签样本用 `+` 连接标签，并只放一份图片：

```text
evaluation-data/
├─ photo_portrait/
│  └─ portrait-001.jpg
├─ photo_landscape+outdoor/
│  └─ landscape-001.webp
├─ photo_still_life/
│  └─ product-001.png
└─ photo_architecture+indoor/
   └─ interior-001.jpg
```

支持的扩展名为 JPEG、PNG 和 WebP；可在标签目录内继续建立来源或场景子目录。顶层标签必须来自当前 semantic catalog，或使用评测专用的 `unknown` 拒识标签；未知目录名会让评估失败，而不是静默跳过。根目录中的散落文件不会参与评估。阈值校准只针对 `scene` 题材标签，环境/主体标签可以作为困难样本的辅助标注，但不会被错误当作题材模型输出。运行时没有达到阈值时保持无 primary；评测工具仅在报告中把空预测映射为 `unknown`，不等同于运行时自动生成 `photo_abstract`。

## 历史 active8 用户标注批次（0089）

当时离线标注器采用八个 active 题材并移除了 `photo_street`；生产运行时仍是 taxonomy v5 九题材和单一 `primary`。以下是 active8 探索基线，不能代表当前 production7 taxonomy 或完整的人像主体/裁剪链路。与应用匹配的 schema 3 导出共 200 条，其中 198 条为 `confirmed && !review_required`，2 条仍待复核；confirmed 中含 `unknown=3`、多题材 72 条，人像单人 44、多人 32。legacy 街拍记录保留审计信息，不作为 active8 真值；`people_count` 是人像条件元数据，不进入题材指标分母。

按独立组计算的 active8 正/负支持分别是：人像 76/122、风光 54/144、建筑 26/172、静物 59/139、动物 10/188、植物 16/182、交通 2/196、抽象 38/160。已在 ignored run `evaluation-data/annotated-2026-10-23-run1/` 保存导出快照及 198 张匹配缓存；缓存 SHA、JPEG 尺寸上限、独立分组及源导出 size/mtime 核验通过。评分/拟合前以 base seed `20261023`、candidate seed `20261026` 和排序 ID 冻结了 99 fit / 99 validation ID manifest；六类达到每侧至少 8 个独立组正例及 8 个负例，动物和交通为 `insufficient`。以上 GT 支持数不是分类质量数字。

这批标签允许多题材重叠：Top-1/Top-3 命中任一 confirmed 题材即命中，逐类及 micro/macro 指标按真值与预测集合计算。2 条复核记录不计正例、负例或 unknown。新批次原 80 张未标注 holdout 未读、未评分，也不当负例；旧 80 张 calibration 未导出，不进入本轮评估。既有 `semantic-evaluate` CLI 未增加 schema 3 JSON 导入；本轮在独立 ignored run 中用 wrapper 固定分组切分并单独拟合/验证，没有使用 CLI `--calibrate`。

### 本轮一次性验证结果

当前 production9 阈值对本批 198 条 confirmed 输入全部拒识：九个题材的预测数均为 0，报告 `unknownRatio=1.0`。raw production9 Top-1/Top-3 为 49.49%/77.27%，以报告 198 条混合标签记录为分母。active8 的 raw 排名诊断则只含 91 个已知且有支持的样本：Top-1 命中任一真值题材 56/91（61.54%），Top-3 78/91（85.71%）；二者样本范围不同，不能直接比较。

只在 99 fit 上选出的 active8 候选（未训练或更新模型权重）使用 margin `0.0`。冻结后一次性评 99 validation：primary 接受 26、正确 25、错误 1，条件 precision 96.15%，接受 coverage 26.26%，正确 coverage 25.25%。六个支持充足题材的多标签集合指标为 TP/FP/FN 32/3/107，micro precision/recall 91.43%/23.02%，macro precision/recall 65.15%/15.81%。人像与风光相对较好；其余可评题材召回低，动物与交通因 fit/validation 正例不足（4/6、1/1）不可判断。margin 0 和各类阈值只代表本次 fit 候选，不是上线建议；primary 条件 precision 较高不能掩盖 coverage/recall 偏低。

这是一轮冻结 fit / 单次 validation 的 active8 探索，不是模型训练结果、部署准确率、production9 评估或完整人像主体/裁剪链路验收。未调 production 阈值、未切 production taxonomy。逐类 validation 支持及 TP/FP/FN 见 `evaluation-data/annotated-2026-10-23-run1/README.md`、`evaluation-report.json` 与 `summary.csv`；模型、prompt、预处理及分割哈希见 `frozen-candidate.json`。

## 0092 active7 生产题材范围与同批派生复算

0092 当时使用的生产 taxonomy 为 v6，七个题材是人像、风光、建筑、静物、动物、植物（内部 ID `photo_macro`）和抽象；街拍与交通工具仅保留旧数据读取兼容，不再是新标签或筛选选项。unknown 仍表示拒识；未达阈值时运行时不产生 primary，也不会自动改标成抽象。该历史复算沿用七类原阈值及 margin `0.035`。

0092 使用 0089 保存的 recent-v1 GT、244 张缓存 manifest 和 production9 raw score，仅筛取七个保留分数通道，没有重新推理、拟合或调阈值。2 条原 uncertain 与 3 条 confirmed vehicle 记录排除，vehicle 记录待用户复核；剩余 241 条互不重复组。六个有冻结阈值的题材 TP/FP/FN 为 45/10/276，micro precision/recall 为 81.82%/14.02%；primary 接受 45 条、正确 39、已知错类 6，coverage 18.67%、正确 coverage 16.18%。生产七类当前门槛对 241 条全部拒识。动物有 34 个正例但无冻结候选阈值；confirmed unknown 为 0，无法评估 unknown 误接受。Top-1/Top-3 排名诊断为 129/241 与 215/241，不是分类准确率或概率。

这是用户要求移除交通工具后的同批范围复算，不是新的独立验证或质量提升结论；样本按 2026 年 EXIF 日期选取，不代表随机全图库。未覆盖人像 subject/crop 门控。0091 active8 历史基线数字保持在原 run 报告，不能与 active7 的 241 分母混用。逐类和 SHA 证据见 `evaluation-data/recent-validation-2026-10-23-run1/README.md` 及 `active7-report.json`。

## 运行

正式质量评估使用 release 优化和真实本地语义运行时 CPU 后端；默认评估 SigLIP 2 题材候选。报告应明确区分 SigLIP 2 产生的摄影题材主预测、Places365 提供的环境/场景上下文与 raw leaf evidence，以及主体融合结果：

```powershell
cargo run --release --manifest-path src-tauri/Cargo.toml --no-default-features --bin semantic-evaluate -- --data evaluation-data --output benchmark-output/photo-evaluation.json --model siglip2-base --batch-size 4 --calibrate --backend cpu
```

也可运行 `npm.cmd run evaluate:photos` 使用同一默认路径。`--calibrate` 会输出逐类阈值候选和 margin 扫描，但只有每类正、负图片数都达到 `--minimum-samples-per-class`（默认 8 张）时才标记为可校准；此 CLI 不做近重复组去重，也不创建 fit/validation split。0089 historical wrapper 只对纳入拟合的六个 eligible 类保证每 split 每类至少 8 个独立组正例和负例，未使用 `--calibrate`；0092 active7 仅复用这六类的冻结候选并重算支持范围。CLI 通用门槛仍按图片数计，不能描述为独立组保证。工具不会自动改写运行时代码。若需要保留多轮报告，应为每轮选择新的输出文件名；工具不会覆盖旧报告。

当前 MVP 只评估随包的 SigLIP 2 题材模型；历史 TinyCLIP 报告仅作为迁移参考，不再作为运行时选项。

## 输出定义

JSON 报告包含：

- 每类标注图片数、预测数、true positive 数、precision 和 recall；
- Top-1 与 Top-3：按当前题材 taxonomy 的原始候选相似度排序，任一真实题材标签命中即计为成功；
- 多标签 micro/macro precision 和 recall：使用达到当前阈值的标签集合，`unknown` 不参与多标签分母；
- `unknown` 比例：评测工具将运行时无 primary 的空预测映射为评测专用 `unknown` 后的图片比例；它不表示运行时生成了 `photo_abstract`；
- 类别混淆：每个真实标签到原始相似度 Top-1 的计数；
- 每张图片的真实标签、阈值后标签、完整原始相似度、延迟和错误；主体标签需单独统计，不和题材主类混为一组；
- 模型加载时间、推理总耗时、端到端耗时；
- Windows 上通过当前进程统计取得的峰值工作集、CPU 秒和平均单核占用百分比；不可取得时相应字段为 `null`。
- `calibration`：每个 scene 题材的样本量、当前阈值、候选阈值、precision/recall，以及不同互斥 margin 下的覆盖率；样本不足时明确输出 `insufficient_labeled_samples`。

所有比率使用 `0..1`。SigLIP 2 的原始分数是逐标签独立的 `sigmoid(logits_per_image)`，不是未经标注集校准的准确率置信度。推理失败计入样本总数，并作为 Top-1/Top-3 未命中；不会从分母中隐藏。

## 首轮评估重点

评测集应有意覆盖下列易混淆边界，并同时包含困难负样本：

- 单人肖像、合影和背景人物：`photo_portrait`，并单独记录 `portrait` / `group` 主体标签；
- 商业产品照、生活静物和摆拍：`photo_still_life`；
- 广角风景、山地和林地：`photo_landscape` / `photo_macro`；
- 风光与建筑边界：`photo_landscape` / `photo_architecture`；
- 抽象纹理和无法可靠归类的拒识边界：`photo_abstract`，并保留困难负样本。

街拍与交通工具现在是历史兼容标签，不是当前 active 评估类别。PNG 图标 benchmark 仍只用于证明模型加载、推理链路和工程速度，不能代替摄影分类样本。历史“没有授权集”的状态已被 2026-10-23 用户明确授权的本地批次取代；目前有 active8 冻结基线和 active7 同批派生复算，但不足以声称 production accuracy 或部署可用。

## 0093 本地评分链路核查

0093 对既有两批 raw 分数作只读统计：排除 5 条含已退役交通题材记录后为 437 条独立组；七类既有 raw 分数均低于当前生产题材阈值，只有 3 项通过 margin 0.035，且仍因阈值被拒。生产阈值与旧冻结候选阈值间存在约 13–278 倍、逐类不一致的差异；这不是准确率或已确认根因。

本地 INT8 graph 对两个合成 ≤640 thumbnail 的检查表明，Rust CatmullRom resize 与资源配置声明的 BILINEAR 会产生不同输入 tensor 和 logits；同一 graph 的 scale/bias 关系、单次 sigmoid、三 prompt 均值和生产阈值/margin gate 与独立 Python 数学核对一致。该检查没有官方 FP32 数值 reference，也不能从合成样本推断真实图库质量或认定插值解释全部拒识。详见 [0093 运行报告](../evaluation-data/scoring-chain-2026-10-23-run1/README.md)。

## 0094 预处理修正后的单次分组验收（2026-10-23）

在已有两批 446 条标注中，排除 4 条 uncertain 与 5 条含退役交通标签记录后，437 个 active7 独立组按预先固定的 seed 分为 306 fit / 131 内部验收。Fit 只得到人像、风光、动物三类候选；holdout TP/FP/FN 分别为 18/3/24、18/5/32、3/0/8。其余四类无 fit 候选，按零预测计入总漏检。七类合计 39/8/156，micro precision/recall 为 83.0%/20.0%。人像点估计刚过内部复核门槛但只有 21 次预测、区间较宽；风光 precision 未达标；动物仅 3 次预测。primary 候选 margin 0 接受 30 张、29 张正确、1 张错类，coverage 22.9%；这不是整体准确率。

Rust Triangle resize 与本地 Pillow BILINEAR 在 5 个合成 fixture 上最大差 1 个 uint8 值，不代表逐像素一致。旧/新排名分别来自 production9/27 prompts 与 active7/21 prompts，且预处理、INT8 prompt batch 同时改变，排名差一张不是单因素插值对照。production 阈值保持原值，两套分数在 131 张验收集上都全部拒识。unknown 共 3 条且全在 fit，验收集无 unknown；不能据此判断拒识质量。样本已被此前研究，本轮是预先冻结的内部验收，不是全新盲测或外部验证；人像 subject/crop 完整链路也未覆盖。完整分母、错例与限制见 [run 简报](../evaluation-data/preprocess-calibration-2026-10-23-run2/report/overview.html)、[技术报告](../evaluation-data/preprocess-calibration-2026-10-23-run2/report/report.html) 和 [run README](../evaluation-data/preprocess-calibration-2026-10-23-run2/README.md)。

## 0095 七类题材提示词对照（2026-10-23）

在固定 SigLIP2 Base INT8/Triangle/active7/owned-640 条件下，306 个已研究标注组按固定三折 group OOF 比较 A（当前实际文本）、B（标准短名词句式）和 C（具体可观察描述）。七类 TP/FP/FN 为 A `74/14/363`、B `77/15/360`、C `77/12/360`；micro F1 为 `0.281905`、`0.291115`、`0.292776`。预定规则选 C，较 A 仅高约 1.1 个百分点；C 的 refit 阈值只覆盖人像、风光，其余五类禁用并计入漏检。

原 131 组只做一次内部回归：A `35/7/160`、micro F1 `0.295359`；C `32/8/163`、`0.272340`。C 低于 A，但这批数据过去已被反复研究，不是新盲测，也不能反向重选 OOF 赢家；本轮不采用新生产配置。原始证据、逐类指标和限制见 [0095 run README](../evaluation-data/prompt-comparison-2026-10-23-run1/README.md)、[本地汇总](../evaluation-data/prompt-comparison-2026-10-23-run1/report/index.html) 和 [计划](plans/0095-topic-prompt-comparison.md)。
