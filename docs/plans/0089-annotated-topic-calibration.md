# 0089 — 人工题材真值导入与校准评估

- 状态：单次内部验证已完成；active8 候选漏检较多，不作为生产可用模型
- 日期：2026-10-23

## 数据边界与 GT 审计

只读匹配到桌面唯一导出 `topic-calibration-labels.json`：schema 3、200 条完整记录（`e0001`–`e0200`），其中 `confirmed=198`、仍需复核 2 条。只有 `status=confirmed && review_required!=true` 进入真值；含旧 `photo_street` 的 13 条 legacy 记录中，11 条已复核，2 条仍待复核。pending、uncertain 和复核记录均不计真值；旧 `photo_street` 信息原样保留，不转为 `unknown`。确认标注中 `unknown=3`、多题材=72；人像单人 44、多人人像 32。人数是人像条件元数据，不是题材标签。

active 八类真值支持数按独立组计为正/负：人像 76/122、风光 54/144、建筑 26/172、静物 59/139、动物 10/188、植物 16/182、交通 2/196、抽象 38/160。跨新旧批次组隔离已核验。多标签可重叠，各题材正负计数按集合独立计算；不得沿用九类单选下“至少 72 张 holdout”的固定样本数推理。本轮 wrapper 的 `minimum_samples_per_class=8` 组门槛只用于判断每 split 可纳入的 eligible 类；不能声称总共 40 张或某个固定 N 必然足够。原 CLI 仍按图片数而非独立组计数。

保留用户桌面导出原文件。已在唯一且 Git ignored 的 `evaluation-data/annotated-2026-10-23-run1/` 保存导出快照及 198 张已确认记录所匹配的应用自有 canonical `≤640` 缓存；198 项缓存的 SHA、JPEG 尺寸上限和独立组检查通过，导出文件处理前后 size/mtime 相同。未读、解码或复制源原图，未写图库数据库或触发自动重分析。旧 120/280 两批的图片、IDs、进度、manifest、组与 split 不改。原 80 张 holdout 尚未标注，不评分也不算负例；旧 80 张 calibration 未导出，本轮不评分。

## 冻结切分与评估顺序

在任何模型评分或拟合之前，仅依据 198 条已确认 GT 固定了 99 fit / 99 validation ID manifest。以 sorted IDs、base seed `20261023` 搜索第一个满足门槛的均分方案；最终候选 seed 为 `20261026`（candidate index 3），split-manifest SHA-256 为 `f43c292c9a6a24e6dd5a9af028d4a26f3aa41beabfdc0922733802a24ef0f413`。总正负支持都至少 16 的题材，在 fit 与 validation 两侧各有至少 8 个独立组正例和 8 个独立组负例。六类达到此双侧门槛；动物（fit/validation 正例 4/6）和交通（1/1）标记 `insufficient`，不拟合、不作类别质量判断。validation 只评一次，没有据其结果调阈值或 margin。

使用现有 CLI，不改 CLI 或生产代码：CPU、batch size 4 推理命令以 `--data evaluation-data/annotated-2026-10-23-run1/images` 读取样本、以 `--output evaluation-data/annotated-2026-10-23-run1/raw-production9.json` 保存完整 raw production9 候选证据，不加 `--calibrate`。随后本地分析脚本只用 99 fit 为 active8 六个 eligible 类拟合逐类阈值候选，预定义 margin 网格也只在 fit 上选择，再以冻结候选评 99 validation。本地 wrapper 只对纳入拟合的六个 eligible 类要求每 split 正负各至少 8 个独立组；动物和交通不满足门槛，排除拟合。不能把 wrapper 规则归为原 CLI 的 `--calibrate`，原 CLI 只按每类正、负图片数各至少 8 张判断支持度。冻结证据为 SigLIP2-Base-Patch16-224 ONNX INT8（2026-08-11），权重 SHA-256 `bfe28fe2ccdb685874586648035ea349593e487ce33bd0939b28813681a8f167`，CPU、production9 完整 27 prompts、active8 overlay 24 prompts；输入为应用自有 `grid-640-v1` JPEG，最大尺寸 640，直接缩放到 224×224，RGB mean/std 0.5，token length 64。未训练或更新模型权重；冻结候选在 fit 选择 margin `0.0`，这是探索参数而非部署建议。raw 报告、candidate、评估报告及逐类 CSV 保存在 run；完整 prompt、预处理、分数语义和哈希见 `frozen-candidate.json`。此 active8 探索 overlay 不等于 production9，也不覆盖人像主体/裁剪的完整生产链路；不写生产阈值、taxonomy、数据库或旧评估目录，不加依赖。

## 单次验证结果

原 production9 阈值与拒识规则对 198 张 confirmed 输入全部拒识：九个题材的 `predictedCount` 均为 0，`unknownRatio=1.0`。同一 raw report 的无阈值 Top-1/Top-3 排序诊断分别为 49.49% / 77.27%，分母是报告的 198 条混合标注记录；它不能和下方仅针对 91 条已知且 supported 样本、active8 题材集合的排序结果直接比较。这提供了“raw 有候选排序但现有门槛全拒识”的直接证据，不证明单一模型/阈值是所有问题的根因。

99 张冻结 validation 上，primary 阶段候选接受 26 张、正确 25 张、错误 1 张：条件 precision 96.15%，接受 coverage 26.26%，正确 coverage 25.25%。这是 fit 选出 `margin=0.0` 候选后的单次内部验证，覆盖较低且漏检明显，不能称为部署准确率或生产可用。

六个支持充足题材的集合指标合计 TP/FP/FN 为 32/3/107，micro precision 91.43%、micro recall 23.02%；macro precision 65.15%、macro recall 15.81%。人像与风光相对较好；建筑虽只有 1 个 TP、recall 7.14%，静物 recall 3.85%、植物（macro）没有 TP、抽象 recall 5.26%，整体漏检突出。动物和交通因 fit/validation 正例不足（4/6、1/1）不生成指标。逐类 validation 支持数、TP/FP/FN 与 precision/recall 以 `evaluation-report.json` / `summary.csv` 为准。

未设阈值或 margin 的 active8 raw 排名诊断只覆盖 91 个已知且受支持样本，Top-1 任一真值命中 56/91（61.54%），Top-3 命中 78/91（85.71%）；该排序诊断不等同于拒识后的分类质量。primary 候选与多标签集合指标口径不同，不能混用。人像和风光召回相对较高，其余已支持类别仍弱；动物和交通没有足够支持，不能判断。完整证据和限制见 run 的中文 `README.md`、`evaluation-report.json`、`frozen-candidate.json` 与 `raw-production9.json`。

## 验收与限制

开发测试只使用 test-owned 合成 GT 与缓存夹具：GT/split 准备夹具 5/5、分析逻辑合成夹具 7/7 通过。用户导出和授权缓存仅作为正常评估任务输入，不作为测试数据。已核验 JSON/schema/ID、GT 分布、分组、198 项缓存映射、fit/validation 隔离、模型/提示词/预处理冻结及 raw 证据。第一次推理命令因输入 `images/` 顶层题材目录使用 slug 而非 CLI 约定的 `photo_*` 格式，在加载模型前退出；只修正 run 内输入目录格式后完成运行，不属于模型失败。用户原始 80 张 holdout 未标注，未读取且未参与评分；旧 80 张 calibration 未导出，也未参与。未运行全项目测试/build或生产模型链路评估。模型候选不达可部署标准；需增加独立授权 GT 并复核更多漏检后，另行设计验证，不能用这次 validation 调参。任何正式部署仍须独立评审并同步 production taxonomy/evaluator；本轮未改生产阈值、标签、数据库、依赖或原有样本。
