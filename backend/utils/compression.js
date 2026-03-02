const { execFile } = require('child_process');
const path = require('path');
const fs = require('fs').promises;
const AdmZip = require('adm-zip');

// 压缩工具路径
const COMPRESSION_TOOL_PATH = path.join(__dirname, '..', '..', 'target', 'debug', 'lz77_huffman_optimized.exe');

/**
 * 执行压缩操作
 * @param {string} inputPath - 输入文件路径
 * @param {string} outputPath - 输出文件路径
 * @param {number} level - 压缩级别 (1-9)
 * @param {number} threads - 线程数 (0 表示使用 CPU 核心数)
 * @returns {Promise<void>}
 */
exports.compressFile = async (inputPath, outputPath, level = 6, threads = 0) => {
    return new Promise((resolve, reject) => {
        // 构建命令参数
        const args = ['compress', inputPath, outputPath, '--level', level.toString()];
        if (threads > 0) {
            args.push('--threads', threads.toString());
        }
        
        // 执行压缩命令
        execFile(COMPRESSION_TOOL_PATH, args, (error, stdout, stderr) => {
            if (error) {
                console.error('压缩失败:', error.message);
                console.error(' stderr:', stderr);
                reject(new Error(`压缩失败: ${error.message}`));
                return;
            }
            console.log('压缩成功:', stdout);
            resolve();
        });
    });
};

/**
 * 执行解压缩操作
 * @param {string} inputPath - 输入文件路径
 * @param {string} outputPath - 输出文件路径
 * @returns {Promise<void>}
 */
exports.decompressFile = async (inputPath, outputPath) => {
    return new Promise((resolve, reject) => {
        // 执行解压缩命令
        execFile(COMPRESSION_TOOL_PATH, ['decompress', inputPath, outputPath], (error, stdout, stderr) => {
            if (error) {
                console.error('解压缩失败:', error.message);
                console.error(' stderr:', stderr);
                reject(new Error(`解压缩失败: ${error.message}`));
                return;
            }
            console.log('解压缩成功:', stdout);
            resolve();
        });
    });
};

/**
 * 检查压缩工具是否存在
 * @returns {Promise<boolean>}
 */
exports.checkCompressionTool = async () => {
    try {
        await fs.access(COMPRESSION_TOOL_PATH);
        return true;
    } catch (error) {
        console.error('压缩工具不存在，请先构建项目:', error.message);
        return false;
    }
};

/**
 * 检测文件是否为.zip格式
 * @param {string} filePath - 文件路径
 * @returns {boolean}
 */
exports.isZipFile = (filePath) => {
    return filePath.toLowerCase().endsWith('.zip');
};

/**
 * 解压缩.zip文件
 * @param {string} inputPath - 输入文件路径
 * @param {string} outputDir - 输出目录路径
 * @returns {Promise<void>}
 */
exports.decompressZipFile = async (inputPath, outputDir) => {
    try {
        // 确保输出目录存在
        await fs.mkdir(outputDir, { recursive: true });
        
        // 使用AdmZip解压缩文件
        const zip = new AdmZip(inputPath);
        zip.extractAllTo(outputDir, true);
        
        console.log('ZIP文件解压缩成功:', inputPath, '->', outputDir);
    } catch (error) {
        console.error('ZIP文件解压缩失败:', error.message);
        throw new Error(`ZIP文件解压缩失败: ${error.message}`);
    }
};

/**
 * 执行文件夹压缩操作
 * @param {string} inputPath - 输入文件夹路径
 * @param {string} outputPath - 输出文件路径
 * @param {number} level - 压缩级别 (1-9)
 * @param {number} threads - 线程数 (0 表示使用 CPU 核心数)
 * @returns {Promise<void>}
 */
exports.compressFolder = async (inputPath, outputPath, level = 6, threads = 0) => {
    return new Promise((resolve, reject) => {
        // 构建命令参数
        const args = ['compress-folder', inputPath, outputPath, '--level', level.toString()];
        if (threads > 0) {
            args.push('--threads', threads.toString());
        }
        
        // 执行压缩命令
        execFile(COMPRESSION_TOOL_PATH, args, (error, stdout, stderr) => {
            if (error) {
                console.error('文件夹压缩失败:', error.message);
                console.error(' stderr:', stderr);
                reject(new Error(`文件夹压缩失败: ${error.message}`));
                return;
            }
            console.log('文件夹压缩成功:', stdout);
            resolve();
        });
    });
};

/**
 * 执行文件夹解压缩操作
 * @param {string} inputPath - 输入文件路径
 * @param {string} outputPath - 输出文件夹路径
 * @returns {Promise<void>}
 */
exports.decompressFolder = async (inputPath, outputPath) => {
    return new Promise((resolve, reject) => {
        // 执行解压缩命令
        execFile(COMPRESSION_TOOL_PATH, ['decompress-folder', inputPath, outputPath], (error, stdout, stderr) => {
            if (error) {
                console.error('文件夹解压缩失败:', error.message);
                console.error(' stderr:', stderr);
                reject(new Error(`文件夹解压缩失败: ${error.message}`));
                return;
            }
            console.log('文件夹解压缩成功:', stdout);
            resolve();
        });
    });
};
