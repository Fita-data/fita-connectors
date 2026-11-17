//! Writes the synthetic workbook used by connector-doctor scenarios to the directory given as the
//! first argument. Same shape as the workbook in tests/protocol.rs: three sheets, a title row,
//! column names in row 3.

use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: doctor_fixtures <dir>");
    let mut book = Workbook::new();
    let date = Format::new().set_num_format("yyyy-mm-dd");

    let customers = book.add_worksheet().set_name("Customers").unwrap();
    customers
        .write(0, 0, "Customer list, synthetic test data")
        .unwrap();
    for (col, name) in ["Id", "Name", "Email", "Active", "Since", "Balance"]
        .iter()
        .enumerate()
    {
        customers.write(2, col as u16, *name).unwrap();
    }
    let rows = [
        (1, "Example Trading One", "one@example.test", true, 150.25),
        (2, "Sample Goods Two", "two@example.test", false, -20.0),
        (3, "Demo Supplies Three", "three@example.test", true, 0.5),
    ];
    for (i, (id, name, email, active, balance)) in rows.iter().enumerate() {
        let r = 3 + i as u32;
        customers.write(r, 0, *id).unwrap();
        customers.write(r, 1, *name).unwrap();
        customers.write(r, 2, *email).unwrap();
        customers.write_boolean(r, 3, *active).unwrap();
        customers
            .write_datetime_with_format(
                r,
                4,
                ExcelDateTime::from_ymd(2024, 1, 10 + i as u8).unwrap(),
                &date,
            )
            .unwrap();
        customers.write(r, 5, *balance).unwrap();
    }

    let products = book.add_worksheet().set_name("Products").unwrap();
    products.write(0, 0, "Product list, synthetic").unwrap();
    products.write(2, 0, "Code").unwrap();
    products.write(2, 1, "Description").unwrap();
    for i in 0..2_500u32 {
        products.write(3 + i, 0, format!("P{:05}", i + 1)).unwrap();
        products
            .write(3 + i, 1, format!("Test product {}", i + 1))
            .unwrap();
    }

    let notes = book.add_worksheet().set_name("Notes").unwrap();
    notes.write(2, 0, "Note").unwrap();
    notes.write(3, 0, "not selected").unwrap();

    book.save(std::path::Path::new(&dir).join("book.xlsx"))
        .unwrap();
}
