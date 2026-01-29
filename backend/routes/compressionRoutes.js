const express = require('express');
const multer = require('multer');
const path = require('path');
const fs = require('fs').promises;
const { compressFile, decompressFile, checkCompressionTool, isZipFile, decompressZipFile } = require('../utils/compression');
const { initTempDir, generateTempPath, cleanupTempFile, getFileSize } = require('../utils/fileHandler');

const router = express.Router();

// 初始化临时目录
initTempDir().catch(console.error);

// 检查压缩工具是否存在
let compressionToolAvailable = false;
checkCompressionTool().then(available => {
    compressionToolAvailable = available;
    if (!available) {
        console.warn('压缩工具不可用，请先构建 Rust 项目: cargo build');
    }
});

// 配置 multer 存储
const storage = multer.memoryStorage();
const upload = multer({ 
    storage,
    limits: {
        fileSize: 1024 * 1024 * 1024, // 1GB 文件大小限制
    }
});

/**
 * 压缩文件 API
 * POST /api/compress
 */
router.post('/compress', upload.single('file'), async (req, res) => {
    try {
        // 检查压缩工具是否可用
        if (!compressionToolAvailable) {
            return res.status(503).json({
                success: false,
                error: '压缩工具不可用，请先构建 Rust 项目: cargo build'
            });
        }

        // 检查文件是否上传
        if (!req.file) {
            return res.status(400).json({
                success: false,
                error: '请上传文件'
            });
        }

        // 获取压缩级别
        const level = parseInt(req.body.level) || 6;
        if (level < 1 || level > 9) {
            return res.status(400).json({
                success: false,
                error: '压缩级别必须在 1-9 之间'
            });
        }

        // 获取线程数
        const threads = parseInt(req.body.threads) || 0;
        if (threads < 0) {
            return res.status(400).json({
                success: false,
                error: '线程数必须大于等于 0'
            });
        }

        // 生成临时文件路径
        const inputPath = generateTempPath(req.file.originalname);
        const outputPath = generateTempPath(`${path.basename(req.file.originalname, path.extname(req.file.originalname))}.bin`);

        try {
            // 保存上传的文件
            await fs.writeFile(inputPath, req.file.buffer);

            // 验证文件是否成功写入
            const inputFileExists = await fs.access(inputPath).then(() => true).catch(() => false);
            if (!inputFileExists) {
                throw new Error('临时文件创建失败');
            }

            // 从上传的文件直接获取原始大小（更可靠）
            const originalSize = req.file.size;

            // 执行压缩
            await compressFile(inputPath, outputPath, level, threads);

            // 验证压缩文件是否生成
            const outputFileExists = await fs.access(outputPath).then(() => true).catch(() => false);
            if (!outputFileExists) {
                throw new Error('压缩文件生成失败');
            }

            // 获取压缩后文件大小
            const compressedSize = await getFileSize(outputPath);

            // 确保文件大小有效
            if (originalSize === 0) {
                throw new Error('原始文件大小为0，请检查文件内容');
            }
            if (compressedSize === 0) {
                throw new Error('压缩后文件大小为0，压缩失败');
            }

            // 读取压缩后的文件
            const compressedBuffer = await fs.readFile(outputPath);

            // 设置响应头
            res.setHeader('Content-Type', 'application/octet-stream');
            res.setHeader('Content-Disposition', `attachment; filename="${path.basename(outputPath)}"`);
            res.setHeader('X-Original-Size', originalSize);
            res.setHeader('X-Compressed-Size', compressedSize);
            res.setHeader('X-Compression-Ratio', (compressedSize / originalSize).toFixed(2));

            // 返回压缩后的文件
            res.status(200).send(compressedBuffer);
        } finally {
            // 清理临时文件
            await Promise.all([
                cleanupTempFile(inputPath),
                cleanupTempFile(outputPath)
            ]);
        }

    } catch (error) {
        console.error('压缩请求处理失败:', error.message);
        res.status(500).json({
            success: false,
            error: `压缩失败: ${error.message}`
        });
    }
});

/**
 * 解压缩文件 API
 * POST /api/decompress
 */
router.post('/decompress', upload.single('file'), async (req, res) => {
    try {
        // 检查文件是否上传
        if (!req.file) {
            return res.status(400).json({
                success: false,
                error: '请上传文件'
            });
        }

        // 生成临时文件路径
        const inputPath = generateTempPath(req.file.originalname);
        const outputDir = path.join(path.dirname(inputPath), `decompress_${path.basename(inputPath, path.extname(inputPath))}`);

        try {
            // 保存上传的文件
            await fs.writeFile(inputPath, req.file.buffer);
            await fs.mkdir(outputDir, { recursive: true });

            let decompressedFiles = [];
            let decompressedSize = 0;

            // 检测文件格式
            if (isZipFile(inputPath)) {
                // 处理.zip文件
                await decompressZipFile(inputPath, outputDir);
                
                // 获取解压后的文件列表
                const files = await fs.readdir(outputDir);
                decompressedFiles = files.map(file => path.join(outputDir, file));
                
                // 计算解压后总大小
                for (const filePath of decompressedFiles) {
                    const stats = await fs.stat(filePath);
                    if (stats.isFile()) {
                        decompressedSize += stats.size;
                    }
                }
            } else {
                // 处理自定义格式文件，需要检查压缩工具是否可用
                if (!compressionToolAvailable) {
                    return res.status(503).json({
                        success: false,
                        error: '压缩工具不可用，请先构建 Rust 项目: cargo build'
                    });
                }

                const outputPath = path.join(outputDir, 'decompressed_file');
                await decompressFile(inputPath, outputPath);
                decompressedFiles.push(outputPath);
                decompressedSize = await getFileSize(outputPath);
            }

            // 处理解压结果
            if (decompressedFiles.length === 0) {
                throw new Error('解压缩未生成任何文件');
            }

            // 读取第一个解压后的文件（简化处理，实际可能需要根据情况返回多个文件）
            const firstFile = decompressedFiles[0];
            const decompressedBuffer = await fs.readFile(firstFile);

            // 获取压缩文件大小
            const compressedSize = req.file.size;

            // 确保文件大小有效
            if (compressedSize === 0) {
                throw new Error('压缩文件大小为0，请检查文件内容');
            }
            if (decompressedSize === 0) {
                throw new Error('解压后文件大小为0，解压失败');
            }

            // 设置响应头
            res.setHeader('Content-Type', 'application/octet-stream');
            res.setHeader('Content-Disposition', `attachment; filename="${path.basename(firstFile)}"`);
            res.setHeader('X-Compressed-Size', compressedSize);
            res.setHeader('X-Decompressed-Size', decompressedSize);

            // 返回解压后的文件
            res.status(200).send(decompressedBuffer);
        } finally {
            // 清理临时文件和目录
            await Promise.all([
                cleanupTempFile(inputPath),
                fs.rm(outputDir, { recursive: true, force: true }).catch(() => {})
            ]);
        }

    } catch (error) {
        console.error('解压缩请求处理失败:', error.message);
        res.status(500).json({
            success: false,
            error: `解压缩失败: ${error.message}`
        });
    }
});

/**
 * 健康检查 API
 * GET /api/health
 */
router.get('/health', (req, res) => {
    res.status(200).json({
        success: true,
        compressionToolAvailable,
        message: compressionToolAvailable ? '服务正常' : '压缩工具不可用，请先构建 Rust 项目'
    });
});

module.exports = router;
