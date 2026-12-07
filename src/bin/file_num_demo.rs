fn main() -> anyhow::Result<()> {
    let label_dir = std::env::args().skip(1).next().unwrap();
    let file_numbers: Vec<usize> = std::fs::read_dir(&label_dir)?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| {
            name.split(|c| c == '_' || c == '.')
                .skip(1)
                .next()?
                .parse::<usize>()
                .ok()
        })
        .collect();
    println!("{file_numbers:?}");


    let mut result = vec![];
    for file in std::fs::read_dir(&label_dir)? {
        let file = file?;
        let entry = file.file_name().into_string().unwrap();
        let name = entry.split(|c| c == '_' || c == '.').skip(1).next().unwrap();
        println!("name: {name}");
        let name = name.parse::<usize>()?;
        result.push(name);
    }
    println!("{result:?}");
    Ok(())
}
