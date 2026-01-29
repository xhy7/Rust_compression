const fs = require('fs').promises;
const path = require('path');
const crypto = require('crypto');

// 临时文件目录
const TEMP_DIR = path.join(__dirname, '..', 'temp');

/**
 * 初始化临时目录
 */
exports.initTempDir = async () => {
    try {
        await fs.mkdir(TEMP_DIR, { recursive: true });
        console.log('临时目录初始化成功:', TEMP_DIR);
    } catch (error) {
        console.error('临时目录初始化失败:', error.message);
        throw error;
    }
};

/**
 * 生成唯一的临时文件路径
 * @param {string} originalName - 原始文件名
 * @returns {string} 临时文件路径
 */
exports.generateTempPath = (originalName) => {
    const ext = path.extname(originalName);
    const name = crypto.randomBytes(16).toString('hex');
    return path.join(TEMP_DIR, `${name}${ext}`);
};

/**
 * 清理临时文件
 * @param {string} filePath - 文件路径
 */
exports.cleanupTempFile = async (filePath) => {
    try {
        if (filePath && await fs.access(filePath).then(() => true).catch(() => false)) {
            await fs.unlink(filePath);
            console.log('临时文件清理成功:', filePath);
        }
    } catch (error) {
        console.error('临时文件清理失败:', error.message);
        // 清理失败不抛出错误，避免影响主流程
    }
};

/**
 * 读取文件大小
 * @param {string} filePath - 文件路径
 * @returns {Promise<number>} 文件大小（字节）
 */
exports.getFileSize = async (filePath) => {
    try {
        const stats = await fs.stat(filePath);
        return stats.size;
    } catch (error) {
        console.error('获取文件大小失败:', error.message);
        throw error;
    }
};
