const express = require('express');
const cors = require('cors');
const rateLimit = require('express-rate-limit');
const compressionRoutes = require('./routes/compressionRoutes');
const path = require('path');

const app = express();
const PORT = process.env.PORT || 3001;

// 配置 CORS
app.use(cors({
    origin: '*', // 在生产环境中应该设置具体的域名
    methods: ['GET', 'POST', 'PUT', 'DELETE', 'OPTIONS'],
    allowedHeaders: ['Content-Type', 'Authorization'],
    exposedHeaders: ['X-Original-Size', 'X-Compressed-Size', 'X-Decompressed-Size', 'X-Compression-Ratio', 'Content-Disposition']
}));

// 配置请求体解析
app.use(express.json());
app.use(express.urlencoded({ extended: true }));

// 配置请求速率限制
const limiter = rateLimit({
    windowMs: 15 * 60 * 1000, // 15分钟
    max: 100, // 每个IP在windowMs时间内最多100个请求
    standardHeaders: true,
    legacyHeaders: false,
});
app.use(limiter);

// 注册路由
app.use('/api', compressionRoutes);

// 健康检查端点
app.get('/health', (req, res) => {
    res.status(200).json({
        success: true,
        message: '服务正常运行',
        timestamp: new Date().toISOString()
    });
});

// 错误处理中间件
app.use((err, req, res, next) => {
    console.error('全局错误:', err);
    res.status(500).json({
        success: false,
        error: '服务器内部错误'
    });
});

// 404 处理
app.use((req, res) => {
    res.status(404).json({
        success: false,
        error: '请求的资源不存在'
    });
});

// 启动服务器
app.listen(PORT, () => {
    console.log(`服务器运行在 http://localhost:${PORT}`);
    console.log(`API 端点:`);
    console.log(`  - 压缩文件: POST http://localhost:${PORT}/api/compress`);
    console.log(`  - 解压缩文件: POST http://localhost:${PORT}/api/decompress`);
    console.log(`  - 压缩文件夹: POST http://localhost:${PORT}/api/compress-folder`);
    console.log(`  - 解压缩文件夹: POST http://localhost:${PORT}/api/decompress-folder`);
    console.log(`  - 健康检查: GET http://localhost:${PORT}/health`);
});

module.exports = app;
