mod ast;
mod base;
mod error;
mod lexer;
mod llvm;
mod parser;
mod position;
mod print;
mod token;

use clap::{Parser as ClapParser, Subcommand};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use lexer::Lexer;
use parser::Parser;
use print::Printable;
use token::Kind;

#[derive(Subcommand, Debug, PartialEq)]
enum Output {
    Lex {
        #[arg(short, long)]
        input: Option<PathBuf>,
    },
    Parse {
        #[arg(short, long)]
        input: Option<PathBuf>,
    },
    Format {
        #[arg(short, long)]
        input: Option<PathBuf>,
    },
    Compile {
        #[arg(short, long)]
        input: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

#[derive(ClapParser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    output: Output,
}

fn read_input(input: Option<PathBuf>) -> String {
    match input {
        Some(path) => fs::read_to_string(path).expect("Failed to read input file"),
        None => io::read_to_string(io::stdin()).expect("Faild to read from stdin"),
    }
}

fn main() -> ExitCode {
    let args = Args::parse();

    match args.output {
        Output::Lex { input } => {
            let content = read_input(input);
            let lexer = Lexer::from_str(content);
            for lex_result in lexer {
                match lex_result {
                    Ok(token) if token.kind == Kind::Eof => break,
                    Ok(token) => println!("{}", token),
                    Err(e) => {
                        println!("Lexing error: {}", e);
                        return ExitCode::FAILURE;
                    }
                }
            }

            ExitCode::SUCCESS
        }
        Output::Parse { input } => {
            let content = read_input(input);
            let mut parser = Parser::from_str(content);

            match parser.parse() {
                Ok(program) => {
                    println!("{:#?}", program);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    println!("Encountered an error while lexing/parsing: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        Output::Format { input } => {
            let content = read_input(input);
            let mut parser = Parser::from_str(content);

            match parser.parse() {
                Ok(program) => {
                    println!("{}", program.print(0));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    println!("Encountered an error while lexing/parsing: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        Output::Compile { input, output } => {
            let content = read_input(input);
            let mut parser = Parser::from_str(content);

            match parser.parse() {
                Ok(program) => {
                    match program.compile() {
                        Ok(result) => {
                            match output {
                                Some(path) => {
                                    fs::write(path, result).expect("Failed to write to file")
                                }
                                None => println!("{}", result),
                            };
                        }
                        Err(e) => {
                            println!("Encountered an error during compilation: {}", e);
                            return ExitCode::FAILURE;
                        }
                    };

                    ExitCode::SUCCESS
                }
                Err(e) => {
                    println!("Encountered an error while lexing/parsing: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
    }
}
