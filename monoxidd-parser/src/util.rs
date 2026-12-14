//! parser helping functions

use std::mem::size_of;
use std::ops::RangeTo;
use nom::bytes::complete::tag;
use nom::character::complete::{char, i64 as signed, line_ending, space0, space1, u64};
use nom::multi::separated_list0;
use nom::number::complete::double;
use nom::branch::alt;
use nom::combinator::{cut, eof, not, verify, map};
use nom::error::{ContextError, ErrorKind, ParseError, context};
use nom::sequence::{delimited, preceded, terminated};
use nom::{
    AsBytes, Err, IResult, Parser,
    Slice,
};


pub const MAX_CAPACITY: u64 = (usize::MAX / 2 / size_of::<usize>()) as u64;

pub fn word<I, O, E, F>(mut parser: F) -> impl FnMut(I) -> IResult<I, O, E>
where
    I: Clone + Slice<RangeTo<usize>> + AsBytes,
    E: ParseError<I>,
    F: Parser<I, O, E>,
{
    move |i1| {
        let (i2, o) = parser.parse(i1.clone())?;
        match i2.as_bytes().first() {
            Some(c) if !c.is_ascii_alphanumeric() => Ok((i2, o)),
            None => Ok((i2, o)),
            _ => Err(Err::Error(E::from_error_kind(i1, ErrorKind::Fail))),
        }
    }
}

pub fn word_span<I: Slice<RangeTo<usize>> + AsBytes>(input: I) -> I {
    let bytes = input.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b' ' | b'\t' | b'\n' | b'\r' => return input.slice(..i),
            _ => {}
        }
    }
    input
}

#[inline]
pub fn line_span<I: Slice<RangeTo<usize>> + AsBytes>(input: I) -> I {
    match memchr::memchr2(b'\n', b'\r', input.as_bytes()) {
        Some(i) => input.slice(..i),
        None => input,
    }
}

pub fn context_loc<I, E, F, O>(
    span: impl Fn() -> I,
    msg: &'static str,
    mut f: F,
) -> impl FnMut(I) -> IResult<I, O, E>
where
    E: ContextError<I>,
    F: Parser<I, O, E>,
{
    move |input| match f.parse(input) {
        Ok(o) => Ok(o),
        Err(Err::Incomplete(i)) => Err(Err::Incomplete(i)),
        Err(Err::Error(e)) => Err(Err::Error(E::add_context(span(), msg, e))),
        Err(Err::Failure(e)) => Err(Err::Failure(E::add_context(span(), msg, e))),
    }
}

#[inline]
pub fn fail<I: Clone, O, E: ParseError<I> + ContextError<I>>(
    span: I,
    msg: &'static str,
) -> IResult<I, O, E> {
    Err(Err::Failure(E::add_context(
        span.clone(),
        msg,
        E::from_error_kind(span, ErrorKind::Fail),
    )))
}


// A comment line starting with 'c'. Consumes everything until the next '\n'
// (inclusive).
// Does not remove lines starting with the "c p " prefix.
pub fn comment<'a, E: ParseError<&'a [u8]>>(input: &'a [u8]) -> IResult<&'a [u8], (), E> {
    let (input, _) = not(tag("c p "))(input)?;
    let (input, _) = not(tag("c vo "))(input)?;
    let input = char('c')(input)?.0;
    let input = match memchr::memchr(b'\n', input) {
        Some(i) => &input[i + 1..],
        None => &input[input.len()..],
    };
    Ok((input, ()))
}



// A line starting with 'c p weight'
pub fn weight_line<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    input: &'a [u8],
) -> IResult<&'a [u8], (i64, f64), E> {
    // Only the prefix is allowed to fail softly, so other `c p ...` lines can fall through.
    let (input, _) = tag("c p weight")(input)?;

    let inner = |input| {
        let (input, _) = space1(input)?;
        let (input, lit) = signed(input)?;
        let (input, _) = space1(input)?;
        let (input, w) = double(input)?;
        let (input, _) = space1(input)?;
        let (input, _) = tag("0")(input)?;
        let (input, _) = space0(input)?;
        let (input, _) = alt((line_ending, eof))(input)?;
        Ok((input, (lit, w)))
    };

    context(
        "weight line must have format 'c p weight <literal> <weight> 0'",
        cut(inner),
    )(input)
}


/// `c vo [2, 3, 0, 1]`: a list of variable indices, comma separated.
pub fn variable_order_line<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    input: &'a [u8],
) -> IResult<&'a [u8], Vec<usize>, E> {
    // Only the prefix may fail softly, so other lines can fall through.
    let (input, _) = tag("c vo")(input)?;

    let inner = |input: &'a [u8]| {
        let (input, _) = space0(input)?;

        let (input, order) = delimited(
        terminated(char('['), space0),
        separated_list0(
            delimited(space0, char(','), space0),
            map(
                verify(u64, |v: &u64| *v != 0),
                |v| usize::try_from(v).unwrap_or(usize::MAX),
            ),
        ),
        preceded(space0, char(']')),
        )(input)?;

        let (input, _) = space0(input)?;
        let (input, _) = alt((line_ending, eof))(input)?;
        Ok((input, order))
    };

    context("variable order line must have format 'c vo [<var>, <var>, ...]'", cut(inner))(input)
}

pub fn is_permutation(order: &[usize], n: usize) -> bool {
    if order.len() != n {
        return false;
    }
    let mut seen = vec![false; n];
    order.iter().all(|&v| {
        let Some(idx) = v.checked_sub(1) else { return false };
        match seen.get_mut(idx) {
            Some(s) if !*s => {
                *s = true;
                true
            }
            _ => false,
        }
    })
}