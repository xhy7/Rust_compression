//! 集成测试
//!
//! 测试整个压缩和解压缩流程，包括文件 I/O 操作和命令行界面

use std::fs::{read_to_string, write};
use std::process::Command;

#[test]
fn test_compress_decompress_file() {
    // 创建测试文件内容
    let test_content = "This is a test file for compression and decompression.\n".repeat(10);
    let test_input = "test_input.txt";
    let test_compressed = "test_compressed.bin";
    let test_decompressed = "test_decompressed.txt";

    // 写入测试文件
    write(test_input, &test_content).expect("Failed to write test input file");

    // 构建项目
    let build_result = Command::new("cargo")
        .arg("build")
        .output()
        .expect("Failed to build project");
    assert!(
        build_result.status.success(),
        "Build failed: {}",
        String::from_utf8_lossy(&build_result.stderr)
    );

    // 压缩文件（使用命令行）
    let compress_result = Command::new("./target/debug/rust_compression.exe")
        .arg("compress")
        .arg(test_input)
        .arg(test_compressed)
        .output()
        .expect("Failed to run compress command");
    assert!(
        compress_result.status.success(),
        "Compress failed: {}",
        String::from_utf8_lossy(&compress_result.stderr)
    );

    // 解压缩文件（使用命令行）
    let decompress_result = Command::new("./target/debug/rust_compression.exe")
        .arg("decompress")
        .arg(test_compressed)
        .arg(test_decompressed)
        .output()
        .expect("Failed to run decompress command");
    assert!(
        decompress_result.status.success(),
        "Decompress failed: {}",
        String::from_utf8_lossy(&decompress_result.stderr)
    );

    // 读取解压缩后的文件内容
    let decompressed_content =
        read_to_string(test_decompressed).expect("Failed to read decompressed file");

    // 验证解压缩后的内容与原始内容相同
    assert_eq!(decompressed_content, test_content);

    // 清理测试文件
    std::fs::remove_file(test_input).ok();
    std::fs::remove_file(test_compressed).ok();
    std::fs::remove_file(test_decompressed).ok();
}

#[test]
fn test_compress_decompress_empty_file() {
    // 创建空测试文件
    let test_input = "test_empty_input.txt";
    let test_compressed = "test_empty_compressed.bin";
    let test_decompressed = "test_empty_decompressed.txt";

    // 写入空文件
    write(test_input, "").expect("Failed to write empty test input file");

    // 压缩文件（使用命令行）
    let compress_result = Command::new("./target/debug/rust_compression.exe")
        .arg("compress")
        .arg(test_input)
        .arg(test_compressed)
        .output()
        .expect("Failed to run compress command");
    assert!(
        compress_result.status.success(),
        "Compress failed for empty file: {}",
        String::from_utf8_lossy(&compress_result.stderr)
    );

    // 解压缩文件（使用命令行）
    let decompress_result = Command::new("./target/debug/rust_compression.exe")
        .arg("decompress")
        .arg(test_compressed)
        .arg(test_decompressed)
        .output()
        .expect("Failed to run decompress command");
    assert!(
        decompress_result.status.success(),
        "Decompress failed for empty file: {}",
        String::from_utf8_lossy(&decompress_result.stderr)
    );

    // 读取解压缩后的文件内容
    let decompressed_content =
        read_to_string(test_decompressed).expect("Failed to read decompressed file");

    // 验证解压缩后的内容与原始内容相同（都是空）
    assert_eq!(decompressed_content, "");

    // 清理测试文件
    std::fs::remove_file(test_input).ok();
    std::fs::remove_file(test_compressed).ok();
    std::fs::remove_file(test_decompressed).ok();
}

#[test]
fn test_compress_with_different_levels() {
    // 创建测试文件内容
    let test_content = "ABABABABABABABAB";
    let test_input = "test_level_input.txt";

    // 写入测试文件
    write(test_input, test_content).expect("Failed to write test input file");

    // 测试不同压缩级别
    for level in 1..=3 {
        // 只测试 3 个级别，避免测试时间过长
        let test_compressed = format!("test_level_{}.bin", level);
        let test_decompressed = format!("test_level_{}_decompressed.txt", level);

        // 压缩文件（使用命令行）
        let compress_result = Command::new("./target/debug/rust_compression.exe")
            .arg("compress")
            .arg(test_input)
            .arg(&test_compressed)
            .arg("--level")
            .arg(level.to_string())
            .output()
            .expect("Failed to run compress command");
        assert!(
            compress_result.status.success(),
            "Compress failed for level {}: {}",
            level,
            String::from_utf8_lossy(&compress_result.stderr)
        );

        // 解压缩文件（使用命令行）
        let decompress_result = Command::new("./target/debug/rust_compression.exe")
            .arg("decompress")
            .arg(&test_compressed)
            .arg(&test_decompressed)
            .output()
            .expect("Failed to run decompress command");
        assert!(
            decompress_result.status.success(),
            "Decompress failed for level {}: {}",
            level,
            String::from_utf8_lossy(&decompress_result.stderr)
        );

        // 读取解压缩后的文件内容
        let decompressed_content =
            read_to_string(&test_decompressed).expect("Failed to read decompressed file");

        // 验证解压缩后的内容与原始内容相同
        assert_eq!(decompressed_content, test_content);

        // 清理测试文件
        std::fs::remove_file(&test_compressed).ok();
        std::fs::remove_file(&test_decompressed).ok();
    }

    // 清理测试文件
    std::fs::remove_file(test_input).ok();
}
