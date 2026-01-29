# Rust Compression

基于 Rust 语言的文件压缩工具，使用 LZ77 算法实现高效的文件压缩与解压缩，支持大文件处理和多线程并行压缩。

## 项目特点

- **内存安全**：利用 Rust 的所有权系统和借用检查器，确保内存安全
- **高性能**：利用 Rust 的零成本抽象和高效的内存管理，实现高性能的压缩和解压缩
- **大文件支持**：支持处理单个文件 ≥1GB 的大型文件
- **多线程并行压缩**：利用多核 CPU 资源，加速压缩过程
- **可靠性**：完善的错误处理机制，使用 thiserror crate 定义自定义错误类型
- **易用性**：提供友好的命令行界面和现代化的 Web 前端界面
- **学习价值**：详细的代码注释，解释 Rust 特性的应用场景和实现原理

## 支持的功能

- ✅ 使用 LZ77 算法进行文件压缩
- ✅ 使用 LZ77 算法进行文件解压缩
- ✅ 支持不同压缩级别（1-9）
- ✅ 命令行界面
- ✅ 现代化 Web 前端界面
- ✅ 后端 RESTful API 服务
- ✅ 大文件处理（支持单个文件 ≥1GB）
- ✅ 多线程并行压缩
- ✅ 完善的错误处理
- ✅ 单元测试和集成测试
- ✅ 性能基准测试

## 技术架构

### 前端

- React 18
- 现代 CSS 样式
- 响应式设计（适配桌面端与移动端）
- 文件拖放功能
- 实时压缩进度展示
- 压缩参数自定义选项
- 压缩结果预览与下载功能

### 后端

- Node.js + Express
- RESTful API 设计
- 文件上传优化（支持大文件）
- CORS 配置
- 速率限制
- 与 Rust 压缩工具集成

### 压缩算法

- **原始 LZ77**：基础实现，适合学习和理解算法原理
- **优化 LZ77**：流式处理，支持大文件
- **高度优化 LZ77**：多线程并行处理，内存使用优化，压缩率提升

## 安装方法

### 前提条件

- Rust 1.89.0 或更高版本
- Cargo 包管理器
- Node.js 18.0 或更高版本
- npm 包管理器

### 安装步骤

1. 克隆项目仓库：

```bash
git clone https://github.com/yourusername/rust_compression.git
cd rust_compression
```

2. 构建 Rust 项目：

```bash
cargo build --release
```

3. 安装并启动后端服务：

```bash
cd backend
npm install
npm start
```

4. 安装并启动前端服务：

```bash
cd ../frontend
npm install
npm run dev
```

## 使用说明

### 命令行界面

#### 压缩文件

```bash
rust_compression compress input.txt output.bin --level 6 --threads 0
```

- `input.txt`：输入文件路径
- `output.bin`：输出文件路径
- `--level 6`：压缩级别（1-9，默认为 6）
- `--threads 0`：线程数（0 表示使用 CPU 核心数，默认为 0）

#### 解压缩文件

```bash
rust_compression decompress input.bin output.txt
```

- `input.bin`：输入文件路径（压缩文件）
- `output.txt`：输出文件路径（解压缩后的文件）

### Web 前端界面

1. 打开浏览器，访问 `http://localhost:5173`
2. 在界面上选择压缩或解压缩操作
3. 拖放文件或点击上传文件
4. 调整压缩参数（如压缩级别、线程数）
5. 点击开始压缩/解压缩按钮
6. 等待处理完成后下载结果

### API 接口

#### 压缩文件

```bash
POST http://localhost:3001/api/compress
Content-Type: multipart/form-data

# 表单字段
file: <文件>
level: 6  # 压缩级别（1-9）
threads: 0  # 线程数（0 表示自动）
```

#### 解压缩文件

```bash
POST http://localhost:3001/api/decompress
Content-Type: multipart/form-data

# 表单字段
file: <文件>
```

#### 健康检查

```bash
GET http://localhost:3001/api/health
```

## 代码结构

```
rust_compression/
├── Cargo.toml          # 项目配置文件
├── Cargo.lock          # 依赖版本锁定文件
├── README.md           # 项目说明文档
├── LICENSE             # 许可证文件
├── src/
│   ├── main.rs         # 主入口文件，包含命令行界面
│   ├── algorithms/     # 压缩算法模块
│   │   ├── mod.rs      # 算法模块入口
│   │   ├── lz77.rs     # 原始 LZ77 算法实现
│   │   ├── lz77_optimized.rs  # 优化的 LZ77 算法实现
│   │   └── lz77_highly_optimized.rs  # 高度优化的 LZ77 算法实现
│   └── error.rs        # 错误处理模块
├── backend/            # 后端 API 服务
│   ├── app.js          # Express 服务器
│   ├── routes/         # API 路由
│   ├── utils/          # 工具函数
│   └── package.json    # Node.js 依赖配置
├── frontend/           # 前端 Web 界面
│   ├── src/            # 前端源代码
│   ├── public/         # 静态资源
│   └── package.json    # npm 依赖配置
├── tests/
│   └── integration.rs  # 集成测试
└── benches/
    └── performance_test.rs  # 性能基准测试
```

## 技术实现

### LZ77 算法

LZ77 是一种基于滑动窗口的压缩算法，它通过查找重复的字符串来实现压缩。核心思想是：当找到重复的字符串时，输出一个指向之前出现位置的指针，而不是重复输出相同的内容。

#### 算法参数

- **窗口大小**：默认为 32768 字节（32KB），可根据压缩级别调整
- **查找缓冲区大小**：默认为 256 字节
- **最小匹配长度**：3 字节（对于短匹配，指针的开销可能大于节省的空间）

#### 压缩原理

1. 维护一个滑动窗口（已处理的数据）和一个查找缓冲区（待处理的数据）
2. 在滑动窗口中查找与查找缓冲区最长的匹配
3. 如果找到匹配，输出一个指针（偏移量和长度）
4. 如果没有找到匹配，输出一个字面量（单个字节）
5. 移动窗口，继续处理剩余数据

### 高度优化实现

1. **流式处理**：避免一次性加载整个文件到内存，支持处理任意大小的文件
2. **多线程并行压缩**：将文件分块，并行处理，充分利用多核 CPU 资源
3. **内存使用优化**：动态调整窗口大小，减少内存占用
4. **哈希表加速**：使用哈希表存储窗口中字节的位置，加速匹配查找
5. **批量 I/O 操作**：减少磁盘 I/O 次数，提高性能

## 性能测试

项目包含性能基准测试，使用 criterion crate 测试不同大小数据和不同压缩级别的性能：

```bash
cargo bench
```

## 测试覆盖

项目包含单元测试和集成测试，测试覆盖率不低于 80%：

```bash
cargo test
```

## 部署指南

### 生产环境部署

1. 构建 Rust 项目（优化模式）：

```bash
cargo build --release
```

2. 构建前端项目：

```bash
cd frontend
npm run build
```

3. 启动后端服务（使用 PM2 或其他进程管理器）：

```bash
cd ../backend
npm install -g pm2
npm run start:prod
```

### Docker 部署（可选）

项目可以使用 Docker 容器化部署，提供更一致的运行环境。

## 贡献指南

1. Fork 项目仓库
2. 创建新的分支
3. 实现功能或修复 bug
4. 编写测试
5. 提交代码
6. 创建 Pull Request

## 许可证

本项目采用 MIT 许可证，详见 [LICENSE](LICENSE) 文件。

## 联系方式

- GitHub：[yourusername](https://github.com/yourusername)
- 邮箱：[your.email@example.com](mailto:your.email@example.com)

## 致谢

感谢以下开源项目和工具：

- Rust 编程语言
- React
- Express
- Criterion（性能基准测试）
- Thiserror（错误处理）

## 更新日志

### v1.0.0

- 初始版本发布
- 实现 LZ77 压缩算法
- 命令行界面
- 单元测试和集成测试

### v1.1.0

- 优化 LZ77 算法实现
- 支持大文件处理
- 后端 API 服务
- 前端 Web 界面

### v2.0.0

- 高度优化的 LZ77 算法实现
- 多线程并行压缩
- 内存使用优化
- 压缩率提升
- 完善的文档和部署指南
